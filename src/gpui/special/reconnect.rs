//! Shell がネットワーク全体を「未接続」と判定したときだけ、ローカルの OS 情報を確認する。
//! UNC サーバーの応答待ち・権限エラー・タイムアウトには自動で再接続しない。
use super::{Explorer, Pending, Special, Virtual, navigation};
use gpui::{AppContext, Context};
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use windows::Win32::{
    Foundation::NO_ERROR,
    NetworkManagement::IpHelper::GetNetworkConnectivityHint,
    Networking::WinSock::{
        NL_NETWORK_CONNECTIVITY_HINT, NL_NETWORK_CONNECTIVITY_LEVEL_HINT,
        NetworkConnectivityLevelHintInternetAccess as INTERNET,
        NetworkConnectivityLevelHintLocalAccess as LOCAL,
        NetworkConnectivityLevelHintNone as OFFLINE,
    },
};

#[derive(Default)]
struct Transition {
    observed_offline: bool,
}

impl Transition {
    fn reconnected(&mut self, level: NL_NETWORK_CONNECTIVITY_LEVEL_HINT) -> bool {
        match level {
            OFFLINE => {
                self.observed_offline = true;
                false
            }
            LOCAL | INTERNET => std::mem::take(&mut self.observed_offline),
            // 状態不明・非公開・認証待ちのネットワークでは再検索しない。
            _ => false,
        }
    }
}

impl Special {
    pub(in crate::gui) fn pause_network(&mut self) {
        if self.reconnect.is_some()
            || (self.pending.is_some()
                && self.location.as_ref().is_some_and(|(_, path)| {
                    navigation::virtual_place(path) == Some(Virtual::Network)
                }))
        {
            self.reset();
        }
    }

    fn current_retry(&self, token: &Arc<AtomicBool>, id: u64, path: &Path) -> bool {
        self.at(id, path)
            && navigation::virtual_place(path) == Some(Virtual::Network)
            && self.pending.is_none()
            && self
                .reconnect
                .as_ref()
                .is_some_and(|request| Arc::ptr_eq(&request.0, token))
    }
}

impl Explorer {
    pub(super) fn wait_for_reconnect(&mut self, cx: &mut Context<Self>) {
        if !self.special.at(self.tab().id, self.tab().path()) {
            return;
        }
        let token = Arc::new(AtomicBool::new(false));
        self.special.reconnect = Some(Pending(token.clone()));
        let stop = token.clone();
        let executor = cx.background_executor().clone();
        let task = cx.background_spawn(async move {
            let mut transition = Transition::default();
            while !stop.load(Ordering::Relaxed) {
                let mut hint = NL_NETWORK_CONNECTIVITY_HINT::default();
                // Windows 10 2004 以降。書き込み先は呼び出し中だけ有効なローカル変数。
                if unsafe { GetNetworkConnectivityHint(&mut hint) } != NO_ERROR {
                    return false;
                }
                if transition.reconnected(hint.ConnectivityLevel) {
                    return true;
                }
                executor.timer(Duration::from_secs(2)).await;
            }
            false
        });
        cx.spawn(async move |this, cx| {
            if !task.await {
                return;
            }
            let _ = this.update(cx, |this, cx| {
                // F5・タブ移動・ペイン非表示より前の通知は採用しない。
                if this
                    .special
                    .current_retry(&token, this.tab().id, this.tab().path())
                {
                    this.special.reset();
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fast_explorer::navigation::NETWORK;
    use windows::Win32::Networking::WinSock::{
        NetworkConnectivityLevelHintConstrainedInternetAccess as CAPTIVE,
        NetworkConnectivityLevelHintUnknown as UNKNOWN,
    };

    #[test]
    fn shared_search_and_server_errors_do_not_start_offline_retries() {
        use crate::network::Browser;
        let ([mut left, mut right], finish) = Browser::simulated_shared(Path::new(NETWORK));
        assert!(left.poll().is_none() && right.poll().is_none());
        finish();
        for mut browser in [left, right] {
            assert!(browser.poll().is_some());
            assert!(!browser.disconnected());
        }
        let mut server = Browser::simulated_server(Path::new(r"\\example"), Some("アクセス拒否"));
        assert!(server.poll().unwrap().1.is_some());
        assert!(!server.disconnected());
    }

    #[test]
    fn only_a_real_transition_from_offline_triggers_a_single_retry() {
        let mut watcher = Transition::default();
        for level in [UNKNOWN, LOCAL, INTERNET, OFFLINE, OFFLINE, UNKNOWN, CAPTIVE] {
            assert!(!watcher.reconnected(level));
        }
        assert!(watcher.reconnected(LOCAL));
        assert!(!watcher.reconnected(INTERNET));
        assert!(!watcher.reconnected(OFFLINE));
        assert!(watcher.reconnected(INTERNET));
    }

    #[test]
    fn late_offline_result_does_not_start_another_watch() {
        use super::super::{Source, Update};
        let mut view = Special::default();
        let stale = view.begin();
        let current = view.begin();
        let offline = || {
            let mut update = Update::new(Source::Network(Arc::default()), "", &current);
            update.disconnected = true;
            Ok(update)
        };
        assert!(!view.finish(&stale, offline()));
        assert!(view.finish(&current, offline()));
        assert!(!view.finish(&current, offline()));
    }

    #[test]
    fn switching_tab_refresh_and_hiding_split_invalidate_old_retries() {
        let token = Arc::new(AtomicBool::new(false));
        let mut view = Special {
            location: Some((1, NETWORK.into())),
            reconnect: Some(Pending(token.clone())),
            ..Default::default()
        };
        let network = Path::new(NETWORK);
        assert!(view.current_retry(&token, 1, network));
        assert!(!view.current_retry(&token, 2, network));
        view.pause_network();
        assert!(token.load(Ordering::Relaxed));
        assert!(view.refresh);
        view.location = Some((1, NETWORK.into()));
        let next = Arc::new(AtomicBool::new(false));
        view.reconnect = Some(Pending(next.clone()));
        assert!(!view.current_retry(&token, 1, network));
        view.reset();
        assert!(next.load(Ordering::Relaxed));
        view.location = Some((1, NETWORK.into()));
        let pending = view.begin();
        view.pause_network();
        assert!(pending.load(Ordering::Relaxed));
    }
}
