//! 選択した項目のDACLを取得する。アクセス許可の編集や実効権限の推定は行わない。
use super::*;
use crate::worker::Task;
use std::{collections::HashMap, time::Duration};
use windows::{
    Win32::{
        Security::*,
        System::SystemServices::{ACCESS_ALLOWED_ACE_TYPE, ACCESS_DENIED_ACE_TYPE},
    },
    core::{PCWSTR, PWSTR},
};

impl Dialog {
    pub fn load_security(&mut self, ctx: &Workers) {
        let Some(version) = self.data.and_then(|d| d.version) else {
            return;
        };
        if self.security_task.is_some() || self.security.is_some() {
            return;
        }
        let language = crate::language::current();
        let path = self.path.clone();
        let token = self.token.clone();
        // アカウント名の解決はドメインの応答を待つ場合がある。通常の一覧ワーカーは使わない。
        self.security_task = Some(ctx.submit_share(
            Duration::from_secs(10),
            move |task| {
                let result = Permissions::read(&path, version, &task)
                    .map_err(|e| language.setting_error("情報を取得できませんでした。{0}", &e));
                Message::SecurityReady(token, result)
            },
            Message::SecurityReady(
                self.token.clone(),
                Err(tr("情報を取得できませんでした").into()),
            ),
            Message::SecurityReady(
                self.token.clone(),
                Err(tr("アクセス許可の取得がタイムアウトしました").into()),
            ),
        ));
    }

    pub fn finish_security(&mut self, result: Result<Permissions, String>) {
        self.security_task = None;
        self.security = Some(result);
    }

    #[cfg(test)]
    pub fn has_security_result(&self) -> bool {
        self.security.is_some()
    }
}

#[derive(Clone)]
pub struct Permissions {
    // DACLが存在しない場合と、誰にも許可しない空のDACLは区別する。
    entries: Option<Vec<Entry>>,
}

#[derive(Clone)]
struct Entry {
    kind: u8,
    flags: u8,
    account: Option<String>,
    mask: Option<u32>,
}

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

// 通常の許可・拒否ACEだけを解釈する。オブジェクト別や条件付きACEを
// 単純な許可・拒否として扱うと誤解を招くので、種類とフラグの数値を保持する。
fn parse(ace: &[u8], mut name: impl FnMut(&[u8]) -> String) -> io::Result<Entry> {
    let &[kind, flags, ..] = ace else {
        return Err(invalid());
    };
    let standard = matches!(
        u32::from(kind),
        ACCESS_ALLOWED_ACE_TYPE | ACCESS_DENIED_ACE_TYPE
    );
    let (account, mask) = if standard {
        let mask = u32::from_le_bytes(
            *ace.get(4..)
                .and_then(|a| a.first_chunk())
                .ok_or_else(invalid)?,
        );
        let sid = ace.get(8..).ok_or_else(invalid)?;
        if sid.len() < 8 || sid[0] != 1 || sid[1] > 15 || sid.len() != 8 + usize::from(sid[1]) * 4 {
            return Err(invalid());
        }
        (Some(name(sid)), Some(mask))
    } else {
        (None, None)
    };
    Ok(Entry {
        kind,
        flags,
        account,
        mask,
    })
}

fn sid_text(sid: &[u8]) -> String {
    use std::fmt::Write;
    let authority = sid[2..8].iter().fold(0u64, |n, &b| n * 256 + u64::from(b));
    let mut text = format!("S-1-{authority}");
    for bytes in sid[8..].as_chunks::<4>().0 {
        _ = write!(text, "-{}", u32::from_le_bytes(*bytes));
    }
    text
}

fn account(sid: &[u8]) -> String {
    let mut name = [0u16; 512];
    let mut domain = [0u16; 256];
    let mut n = name.len() as u32;
    let mut d = domain.len() as u32;
    // ACEのSIDはDWORD境界。parseで形式と長さを確認し、参照はAPI呼び出し中だけ。
    let resolved = unsafe {
        LookupAccountSidW(
            PCWSTR::null(),
            PSID(sid.as_ptr().cast_mut().cast()),
            Some(PWSTR(name.as_mut_ptr())),
            &mut n,
            Some(PWSTR(domain.as_mut_ptr())),
            &mut d,
            &mut SID_NAME_USE::default(),
        )
    };
    if resolved.is_err() || n == 0 {
        return sid_text(sid);
    }
    let name = String::from_utf16_lossy(&name[..n as usize]);
    if d == 0 {
        name
    } else {
        format!(
            "{}\\{name}",
            String::from_utf16_lossy(&domain[..d as usize])
        )
    }
}

impl Permissions {
    fn read(path: &Path, version: Version, task: &Task) -> io::Result<Self> {
        let file = OpenOptions::new()
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
            .access_mode((FILE_READ_ATTRIBUTES | READ_CONTROL).0)
            .open(path)?;
        if Version::inspect(&file)? != version {
            return Err(io::Error::other(
                "対象か保存場所が変わりました。プロパティを開き直してください。",
            ));
        }
        let handle = HANDLE(file.as_raw_handle());
        let mut size = 0;
        let flags = DACL_SECURITY_INFORMATION.0;
        // OSが返した自己相対形式の記述子をDWORD単位で確保し、ACEの参照は
        // dataの生存中に限定する。ダイアログに渡すのは所有する文字列と数値だけ。
        let mut entries = Vec::new();
        let mut names = HashMap::<Vec<u8>, String>::new();
        unsafe {
            let probe = GetKernelObjectSecurity(handle, flags, None, 0, &mut size);
            if size == 0 {
                probe?;
                return Err(invalid());
            }
            if size > 128 * 1024 {
                return Err(invalid());
            }
            let mut data = vec![0u32; (size as usize).div_ceil(4)];
            let sd = PSECURITY_DESCRIPTOR(data.as_mut_ptr().cast());
            GetKernelObjectSecurity(handle, flags, Some(sd), size, &mut size)?;
            let mut present = Default::default();
            let mut acl = std::ptr::null_mut();
            GetSecurityDescriptorDacl(sd, &mut present, &mut acl, &mut Default::default())?;
            if !present.as_bool() || acl.is_null() {
                return Ok(Self { entries: None });
            }
            if !IsValidAcl(acl).as_bool() {
                return Err(invalid());
            }
            for i in 0..(*acl).AceCount {
                if task.is_cancelled() {
                    return Err(io::ErrorKind::Interrupted.into());
                }
                let mut ptr = std::ptr::null_mut();
                GetAce(acl, u32::from(i), &mut ptr)?;
                let size = usize::from((*ptr.cast::<ACE_HEADER>()).AceSize);
                let bytes = std::slice::from_raw_parts(ptr.cast::<u8>(), size);
                entries.push(parse(bytes, |sid| {
                    names
                        .entry(sid.to_vec())
                        .or_insert_with(|| account(sid))
                        .clone()
                })?);
            }
        }
        Ok(Self {
            entries: Some(entries),
        })
    }

    pub(super) fn show(&self, ui: &mut egui::Ui) {
        ui.weak(tr(
            "アクセス制御エントリを表示します。実効権限の判定は行いません。",
        ));
        let Some(entries) = &self.entries else {
            ui.label(tr("DACL がありません"));
            return;
        };
        if entries.is_empty() {
            ui.label(tr("DACL は空です"));
            return;
        }
        crate::view::ScrollArea::vertical()
            .max_height(130.)
            .show_rows(ui, 42., entries.len(), |ui, rows| {
                for i in rows {
                    let e = &entries[i];
                    let inherited = if u32::from(e.flags) & INHERITED_ACE.0 != 0 {
                        tr("継承")
                    } else {
                        tr("明示")
                    };
                    let kind = match u32::from(e.kind) {
                        ACCESS_ALLOWED_ACE_TYPE => tr("許可"),
                        ACCESS_DENIED_ACE_TYPE => tr("拒否"),
                        _ => tr("Windows のプロパティ…"),
                    };
                    let heading = format!(
                        "{kind} · {inherited}　{}",
                        e.account.as_deref().unwrap_or_default()
                    );
                    let mut detail = format!("ACE 0x{:02X} · Flags 0x{:02X}", e.kind, e.flags);
                    if let Some(mask) = e.mask {
                        detail = format!("{} · 0x{mask:08X} · {detail}", rights(mask));
                    }
                    if u32::from(e.flags) & INHERIT_ONLY_ACE.0 != 0 {
                        detail = format!("{} · {detail}", tr("継承先のみ"));
                    }
                    ui.allocate_ui(egui::vec2(ui.available_width(), 42.), |ui| {
                        ui.spacing_mut().item_spacing.y = 1.;
                        ui.add(egui::Label::new(&heading).truncate())
                            .on_hover_text(heading);
                        ui.add(egui::Label::new(egui::RichText::new(&detail).small()).truncate())
                            .on_hover_text(detail);
                    });
                }
            });
    }
}

// .NETのFileSystemRights同様、対象がファイルかフォルダーかで意味が変わるビットは併記。
fn rights(mask: u32) -> String {
    if mask == FILE_ALL_ACCESS.0 {
        return "FullControl".into();
    }
    let mut names = Vec::new();
    for (bit, label) in [
        (FILE_READ_DATA, "ReadData/ListDirectory"),
        (FILE_WRITE_DATA, "WriteData/CreateFiles"),
        (FILE_APPEND_DATA, "AppendData/CreateDirectories"),
        (FILE_READ_EA, "ReadExtendedAttributes"),
        (FILE_WRITE_EA, "WriteExtendedAttributes"),
        (FILE_EXECUTE, "ExecuteFile/Traverse"),
        (FILE_DELETE_CHILD, "DeleteSubdirectoriesAndFiles"),
        (FILE_READ_ATTRIBUTES, "ReadAttributes"),
        (FILE_WRITE_ATTRIBUTES, "WriteAttributes"),
        (DELETE, "Delete"),
        (READ_CONTROL, "ReadPermissions"),
        (WRITE_DAC, "ChangePermissions"),
        (WRITE_OWNER, "TakeOwnership"),
        (SYNCHRONIZE, "Synchronize"),
    ] {
        if mask & bit.0 != 0 {
            names.push(label);
        }
    }
    names.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_known_entries_without_guessing_conditional_rules() {
        // Everyone (S-1-1-0) の合成データ。アカウント照会も権限変更も行わない。
        let mut data = [0, 0, 20, 0, 1, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0];
        for (kind, flags) in [(0, 0), (1, 16), (0, 24)] {
            data[0] = kind;
            data[1] = flags;
            let entry = parse(&data, sid_text).unwrap();
            assert_eq!(entry.account.as_deref(), Some("S-1-1-0"));
            assert_eq!((entry.kind, entry.flags), (kind, flags));
            assert_eq!(rights(entry.mask.unwrap()), "ReadData/ListDirectory");
        }
        assert!(parse(&data[..12], sid_text).is_err());
        data[0] = 9;
        let unknown = parse(&data, |_| unreachable!()).unwrap();
        assert_eq!(unknown.kind, 9);
        assert!(unknown.mask.is_none() && unknown.account.is_none());
    }

    #[test]
    fn permissions_read_only_the_matching_test_file() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("テスト");
        std::fs::write(&path, b"old")?;
        let version = Version::read(&path)?;
        let task = Task::default();
        let _permissions = Permissions::read(&path, version, &task)?;
        assert_eq!(version, Version::read(&path)?);
        std::fs::rename(&path, tmp.path().join("退避"))?;
        std::fs::write(&path, b"new")?;
        assert!(Permissions::read(&path, version, &task).is_err());
        Ok(())
    }
}
