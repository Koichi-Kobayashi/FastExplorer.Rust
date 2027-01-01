//! 結合後に空になった親の取り消し。個別のアクセス権が必要な親はそのまま残す。
//! 再作成時には権限を書き換えず、元と同じ権限を継承した場合だけ子を戻す。
use super::*;
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use windows::{
    Wdk::{
        Foundation::OBJECT_ATTRIBUTES,
        Storage::FileSystem::{
            FILE_CREATE, FILE_DIRECTORY_FILE, FILE_OPEN_REPARSE_POINT,
            FILE_SYNCHRONOUS_IO_NONALERT, NtCreateFile,
        },
    },
    Win32::{
        Foundation::{ERROR_NO_TOKEN, FILETIME, OBJ_CASE_INSENSITIVE, UNICODE_STRING},
        Security::{
            ACE_HEADER, DACL_SECURITY_INFORMATION, EqualSid, GROUP_SECURITY_INFORMATION, GetAce,
            GetKernelObjectSecurity, GetSecurityDescriptorControl, GetSecurityDescriptorDacl,
            GetSecurityDescriptorGroup, GetSecurityDescriptorOwner, GetTokenInformation,
            INHERITED_ACE, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
            SE_DACL_PROTECTED, TOKEN_OWNER, TOKEN_PRIMARY_GROUP, TOKEN_QUERY, TokenOwner,
            TokenPrimaryGroup,
        },
        System::IO::IO_STATUS_BLOCK,
        System::Threading::{
            GetCurrentProcess, GetCurrentThread, OpenProcessToken, OpenThreadToken,
        },
    },
    core::PWSTR,
};

/// 作成と同時にハンドルを得る。作成後に同じパスを開き直すと他者の項目に
/// 入れ替わり得るため、検証・日時設定・失敗時の空フォルダー整理までこのまま使う。
pub(crate) fn create_directory(path: &Path) -> io::Result<File> {
    let mut name: Vec<u16> = path
        .file_name()
        .ok_or_else(changed)?
        .encode_wide()
        .collect();
    if !path.is_absolute() || name.contains(&0) || name.contains(&u16::from(b':')) {
        return Err(io::Error::other("フォルダーのパスが不正です"));
    }
    let bytes = u16::try_from(size_of_val(name.as_slice())).map_err(|_| changed())?;
    let leaf = UNICODE_STRING {
        Length: bytes,
        MaximumLength: bytes,
        Buffer: PWSTR(name.as_mut_ptr()),
    };
    // 展開中は親の DELETE ハンドルを保持したまま子を作る。別の操作による
    // 親の移動は呼び出し側のガードで止め、この参照は既存ハンドルと共有する。
    let parent = OpenOptions::new()
        .access_mode(FILE_TRAVERSE.0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
        .open(path.parent().ok_or_else(changed)?)?;
    let attributes = OBJECT_ATTRIBUTES {
        Length: size_of::<OBJECT_ATTRIBUTES>() as u32,
        RootDirectory: HANDLE(parent.as_raw_handle()),
        ObjectName: &leaf,
        Attributes: OBJ_CASE_INSENSITIVE,
        ..Default::default()
    };
    let mut file = HANDLE::default();
    // 名前と親は同期呼び出しの終了まで保持する。FILE_CREATE は同名項目があれば
    // 失敗する。成功時だけ所有権を File に移し、Drop で一度だけハンドルを閉じる。
    unsafe {
        NtCreateFile(
            &mut file,
            FILE_READ_ATTRIBUTES | FILE_WRITE_ATTRIBUTES | READ_CONTROL | DELETE | SYNCHRONIZE,
            &attributes,
            &mut IO_STATUS_BLOCK::default(),
            None,
            FILE_ATTRIBUTE_NORMAL,
            FILE_SHARE_READ,
            FILE_CREATE,
            FILE_DIRECTORY_FILE | FILE_OPEN_REPARSE_POINT | FILE_SYNCHRONOUS_IO_NONALERT,
            None,
            0,
        )
        .ok()?;
        Ok(File::from_raw_handle(file.0))
    }
}

// 自己相対形式の所有者・グループ・DACL を履歴内でのみ比較する。
#[derive(PartialEq, Eq)]
pub(super) struct Access(Vec<u32>);

fn creator_token() -> windows::core::Result<OwnedHandle> {
    unsafe {
        let mut token = HANDLE::default();
        match OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, true, &mut token) {
            Ok(()) => {}
            Err(e) if e.code() == ERROR_NO_TOKEN.to_hresult() => {
                OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)?;
            }
            Err(e) => return Err(e),
        }
        Ok(OwnedHandle::from_raw_handle(token.0))
    }
}

// 所有者とグループは DACL の継承だけでは再現できない。元の親を取り除く前に
// 新規作成時の既定値と比べる。実際に復元するときもセキュリティ記述子全体を照合する。
// 呼び出し元が Windows から取得した有効な SID を、呼び出し中は保持すること。
unsafe fn matches_creator(owner: PSID, group: PSID) -> windows::core::Result<bool> {
    if owner.0.is_null() || group.0.is_null() {
        return Ok(false);
    }
    unsafe {
        let _token = creator_token()?;
        let token = HANDLE(_token.as_raw_handle());
        // 構造体と SID をポインター境界の同じバッファで受け取る。次の取得前に比較する。
        let mut buf = [0usize; 32];
        let mut len = 0;
        let mut query = |kind, buf: &mut [usize; 32]| {
            GetTokenInformation(
                token,
                kind,
                Some(buf.as_mut_ptr().cast()),
                size_of_val(buf) as u32,
                &mut len,
            )
        };
        query(TokenOwner, &mut buf)?;
        if EqualSid(owner, (*buf.as_ptr().cast::<TOKEN_OWNER>()).Owner).is_err() {
            return Ok(false);
        }
        query(TokenPrimaryGroup, &mut buf)?;
        Ok(EqualSid(
            group,
            (*buf.as_ptr().cast::<TOKEN_PRIMARY_GROUP>()).PrimaryGroup,
        )
        .is_ok())
    }
}

impl Access {
    fn descriptor(file: &File) -> io::Result<Vec<u32>> {
        let flags =
            OWNER_SECURITY_INFORMATION | GROUP_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION;
        let handle = HANDLE(file.as_raw_handle());
        let mut required = 0;
        // DWORD 境界に揃えた領域を渡す。ACL と ACE はこの領域が生きている間だけ参照する。
        unsafe {
            let _ = GetKernelObjectSecurity(handle, flags.0, None, 0, &mut required);
            if required == 0 || required > 128 * 1024 {
                return Err(changed());
            }
            let mut data = vec![0u32; (required as usize).div_ceil(4)];
            let sd = PSECURITY_DESCRIPTOR(data.as_mut_ptr().cast());
            GetKernelObjectSecurity(handle, flags.0, Some(sd), required, &mut required)?;
            Ok(data)
        }
    }

    fn read(file: &File) -> io::Result<Option<Self>> {
        let mut data = Self::descriptor(file)?;
        unsafe {
            let sd = PSECURITY_DESCRIPTOR(data.as_mut_ptr().cast());
            let mut control = 0;
            GetSecurityDescriptorControl(sd, &mut control, &mut 0)?;
            let mut present = Default::default();
            let mut acl = std::ptr::null_mut();
            GetSecurityDescriptorDacl(sd, &mut present, &mut acl, &mut Default::default())?;
            if !present.as_bool()
                || acl.is_null()
                || (*acl).AceCount == 0
                || control & SE_DACL_PROTECTED.0 != 0
            {
                return Ok(None);
            }
            for index in 0..(*acl).AceCount {
                let mut ace = std::ptr::null_mut();
                GetAce(acl, u32::from(index), &mut ace)?;
                if (*ace.cast::<ACE_HEADER>()).AceFlags & INHERITED_ACE.0 as u8 == 0 {
                    return Ok(None);
                }
            }
            let mut owner = PSID::default();
            let mut group = PSID::default();
            GetSecurityDescriptorOwner(sd, &mut owner, &mut Default::default())?;
            GetSecurityDescriptorGroup(sd, &mut group, &mut Default::default())?;
            if !matches_creator(owner, group).unwrap_or(false) {
                return Ok(None);
            }
            Ok(Some(Self(data)))
        }
    }

    // 同一ドライブの別の親から移動したフォルダーには、以前の継承規則が
    // 「継承済み」のまま残る場合がある。現行の親から再作成できるかを
    // Windows にメモリ上で計算させる。ディスク上の権限は変更しない。
    fn inheritable_at(&self, path: &Path) -> io::Result<bool> {
        use windows::Win32::Security::{
            CreatePrivateObjectSecurityEx, DestroyPrivateObjectSecurity, GENERIC_MAPPING,
            SEF_DACL_AUTO_INHERIT,
        };
        let parent = OpenOptions::new()
            .access_mode(READ_CONTROL.0)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
            .open(path.parent().ok_or_else(changed)?)?;
        let mut data = Self::descriptor(&parent)?;
        let token = creator_token()?;
        let mapping = GENERIC_MAPPING {
            GenericRead: FILE_GENERIC_READ.0,
            GenericWrite: FILE_GENERIC_WRITE.0,
            GenericExecute: FILE_GENERIC_EXECUTE.0,
            GenericAll: FILE_ALL_ACCESS.0,
        };
        struct Child(PSECURITY_DESCRIPTOR);
        impl Drop for Child {
            fn drop(&mut self) {
                unsafe {
                    let _ = DestroyPrivateObjectSecurity(&raw mut self.0);
                }
            }
        }
        // どちらもWindowsが作った有効な記述子。ACLの未使用領域を除き、
        // 各ACEの種類・順序・継承フラグ・対象・権限をそのまま照合する。
        unsafe {
            let mut child = PSECURITY_DESCRIPTOR::default();
            CreatePrivateObjectSecurityEx(
                Some(PSECURITY_DESCRIPTOR(data.as_mut_ptr().cast())),
                None,
                &mut child,
                None,
                true,
                SEF_DACL_AUTO_INHERIT,
                Some(HANDLE(token.as_raw_handle())),
                &mapping,
            )?;
            let child = Child(child);
            let mut a = std::ptr::null_mut();
            let mut b = std::ptr::null_mut();
            let original = PSECURITY_DESCRIPTOR(self.0.as_ptr().cast_mut().cast());
            let mut present = Default::default();
            GetSecurityDescriptorDacl(original, &mut present, &mut a, &mut Default::default())?;
            GetSecurityDescriptorDacl(child.0, &mut present, &mut b, &mut Default::default())?;
            if a.is_null() || b.is_null() || (*a).AceCount != (*b).AceCount {
                return Ok(false);
            }
            for index in 0..u32::from((*a).AceCount) {
                let mut left = std::ptr::null_mut();
                let mut right = std::ptr::null_mut();
                GetAce(a, index, &mut left)?;
                GetAce(b, index, &mut right)?;
                let len = (*left.cast::<ACE_HEADER>()).AceSize;
                if (*right.cast::<ACE_HEADER>()).AceSize != len
                    || std::slice::from_raw_parts(left.cast::<u8>(), len.into())
                        != std::slice::from_raw_parts(right.cast::<u8>(), len.into())
                {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    fn verify(&self, file: &File) -> io::Result<()> {
        if Self::read(file)?.as_ref() != Some(self) {
            return Err(io::Error::other("結合元フォルダーのアクセス権が異なります"));
        }
        Ok(())
    }
}

// Shell に結合を任せると、子だけ移動して元の親を残すようには指定できない。
// その場合は送出する前に、消えては困る親を含む操作全体を止める。
pub(crate) fn check_shell_merge_source(path: &Path, expected: Version) -> io::Result<()> {
    let directory = OpenOptions::new()
        .access_mode((FILE_READ_ATTRIBUTES | READ_CONTROL).0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
        .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0)
        .open(path)?;
    if !Version::inspect(&directory)?.same_directory(expected) {
        return Err(changed());
    }
    directory_streams(&directory)?;
    if !Access::read(&directory)?.is_some_and(|access| access.inheritable_at(path).unwrap_or(false))
    {
        return Err(io::Error::other(
            "結合元のアクセス権を復元できないため、Windows での結合を中止しました",
        ));
    }
    Ok(())
}

fn open_source(path: &Path, expected: Version) -> io::Result<File> {
    let directory = OpenOptions::new()
        .access_mode((FILE_READ_ATTRIBUTES | READ_CONTROL | DELETE).0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
        .share_mode(FILE_SHARE_READ.0)
        .open(path)?;
    if !Version::inspect(&directory)?.same_directory(expected) {
        return Err(changed());
    }
    directory_streams(&directory)?;
    Ok(directory)
}

fn set_created(directory: &File, time: u64) -> io::Result<()> {
    let created = FILETIME {
        dwLowDateTime: time as u32,
        dwHighDateTime: (time >> 32) as u32,
    };
    // 作成中から保持している同一のハンドルで、作成日時だけを設定する。
    unsafe {
        SetFileTime(
            HANDLE(directory.as_raw_handle()),
            Some(&created),
            None,
            None,
        )?
    };
    Ok(())
}

impl Step {
    pub(crate) fn remove_merged(path: &Path, version: Version) -> io::Result<Option<Self>> {
        let Some(mut step) = ParentCache::default().prepare(path, path, version) else {
            return Ok(None);
        };
        let directory = open_source(path, version)?;
        let Some(access) = Access::read(&directory)? else {
            return Ok(None);
        };
        if !access.inheritable_at(path).unwrap_or(false) {
            return Ok(None);
        }
        step.kind = Kind::RemovedFolder(Arc::new(access));
        dispose(&directory)?;
        Ok(Some(step))
    }

    pub(super) fn replay_merged(&self, redo: bool, access: &Access) -> io::Result<Self> {
        if redo {
            let directory = open_source(&self.to, self.version)?;
            access.verify(&directory)?;
            if !access.inheritable_at(&self.to)? {
                return Err(changed());
            }
            dispose(&directory)?;
            return Ok(self.clone());
        }
        let directory = super::create_directory(&self.to)?;
        let restore = || -> io::Result<Self> {
            access.verify(&directory)?;
            set_created(&directory, self.version.created)?;
            let mut next = self.clone();
            next.version = Version::inspect(&directory)?;
            if next.version.created != self.version.created {
                return Err(io::Error::other("フォルダーの作成日時を復元できません"));
            }
            Ok(next)
        };
        restore().inspect_err(|_| {
            // 失敗時に第三者が作成した子やストリームを削除しない。
            if directory_streams(&directory).is_ok() {
                let _ = dispose(&directory);
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn inherited_permissions_are_not_enough_when_owner_or_group_differs() -> io::Result<()> {
        use windows::Win32::Security::{CreateWellKnownSid, WinNullSid};
        let root = tempfile::tempdir_in(std::env::current_dir()?.join("target"))?;
        let original = root.path().join("結合元");
        fs::create_dir(&original)?;
        let version = Version::read(&original)?;
        let mut access = Access::read(&open_source(&original, version)?)?.ok_or_else(changed)?;
        // 実ファイルの権限は一切変えず、比較する SID だけをメモリ上で入れ替える。
        let sd = PSECURITY_DESCRIPTOR(access.0.as_mut_ptr().cast());
        let mut null_sid = [0u32; 20];
        let other = PSID(null_sid.as_mut_ptr().cast());
        unsafe {
            let mut owner = PSID::default();
            let mut group = PSID::default();
            GetSecurityDescriptorOwner(sd, &mut owner, &mut Default::default())?;
            GetSecurityDescriptorGroup(sd, &mut group, &mut Default::default())?;
            let mut len = size_of_val(&null_sid) as u32;
            CreateWellKnownSid(WinNullSid, None, Some(other), &mut len)?;
            assert!(matches_creator(owner, group)?);
            assert!(!matches_creator(other, group)?);
            assert!(!matches_creator(owner, other)?);
        }
        assert_eq!(Version::read(&original)?, version);
        Ok(())
    }

    #[test]
    fn temp_folder_cleanup_requires_restorable_inheritance() -> io::Result<()> {
        // 既定の一時領域に個別のアクセス許可があっても、その削除を許可しない。
        let base = tempfile::tempdir()?;
        let parent = base.path().join("資料");
        let child = parent.join("月別");
        fs::create_dir_all(&child)?;
        let version = Version::read(&child)?;
        let access = Access::read(&open_source(&child, version)?)?;
        let step = Step::remove_merged(&child, version)?;
        eprintln!("一時領域の継承だけで権限を復元可能 {:?}", access.is_some());
        assert_eq!(step.is_some(), access.is_some());
        if let Some(step) = step {
            assert!(!child.try_exists()?);
            let result = replay(&[step], false);
            assert_eq!(result.done.len(), 1, "{}", result.note());
            assert!(child.is_dir());
        } else {
            assert_eq!(Version::read(&child)?, version);
        }
        Ok(())
    }

    #[test]
    fn creating_a_child_while_holding_the_parent_never_opens_existing_paths() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let parent = dir.path().join("親📁");
        let pinned = create_directory(&parent)?;
        let path = parent.join("子");
        let child = create_directory(&path)?;
        let version = Version::inspect(&child)?;
        assert!(create_directory(&path).is_err());
        drop(child);
        assert!(create_directory(&path).is_err());
        assert_eq!(Version::read(&path)?, version);
        drop(pinned);
        Ok(())
    }

    #[test]
    fn merged_parents_restore_creation_times_and_inherited_permissions_on_each_undo()
    -> io::Result<()> {
        // ユーザーのTEMPには個別のアクセス許可が付く環境もある。
        // 継承だけの条件が必要な試験はビルド先に専用ディレクトリを作る。
        let dir = tempfile::tempdir_in(std::env::current_dir()?.join("target"))?;
        let root = dir.path().join("資料");
        let child = root.join("月別");
        let paths = [&root, &child];
        let mut original = Vec::new();
        for (index, path) in paths.iter().enumerate() {
            let folder = create_directory(path)?;
            set_created(&folder, 132_314_950_000_000_000 + index as u64 * 10_000_000)?;
            original.push((
                Version::inspect(&folder)?,
                Access::read(&folder)?.ok_or_else(|| {
                    io::Error::other("target配下で継承のみのアクセス権を確認できません")
                })?,
            ));
        }
        let from = child.join("一覧.txt");
        let to = dir.path().join("退避.txt");
        fs::write(&from, "保持")?;
        let moved = ParentCache::default()
            .prepare(&from, &to, Version::read(&from)?)
            .unwrap();
        fs::rename(&from, &to)?;
        let mut group = Arc::new(vec![
            moved,
            Step::remove_merged(&child, original[1].0)?.unwrap(),
            Step::remove_merged(&root, original[0].0)?.unwrap(),
        ]);
        for redo in [false, true, false, true] {
            let result = replay(&group, redo);
            assert_eq!(result.done.len(), 3, "{}", result.note());
            if redo {
                assert!(!root.exists());
                assert_eq!(fs::read_to_string(&to)?, "保持");
            } else {
                for (path, (expected, access)) in paths.iter().zip(&original) {
                    let version = Version::read(path)?;
                    assert_eq!(version.created, expected.created);
                    access.verify(&open_source(path, version)?)?;
                }
                assert_eq!(fs::read_to_string(&from)?, "保持");
            }
            group = result.done;
        }
        Ok(())
    }

    #[test]
    #[ignore = "scripts/Test-MergedPermissions.ps1 から2種類の継承元を用意して実行する"]
    fn merged_parent_checks_two_real_inheritance_sources() -> io::Result<()> {
        // このテストでは権限を変更しない。独立に作成した2か所の子が実際に継承した
        // 権限を使い、別の継承元の権限が混ざる場合に復元を拒否できるかを確認する。
        let a = tempfile::tempdir_in(
            std::env::var_os("FAST_EXPLORER_TEST_INHERITANCE")
                .ok_or_else(|| io::Error::other("専用の継承元が必要です"))?,
        )?;
        let b = tempfile::tempdir_in(std::env::current_dir()?.join("target"))?;
        // 検証スクリプトが個別の権限を設定した親は Shell での結合対象にできない。
        // その下にできた継承だけの子は、同じハンドル共有条件で検査を通る。
        let special = a.path().parent().unwrap();
        assert!(check_shell_merge_source(special, Version::read(special)?).is_err());
        let version = Version::read(a.path())?;
        let _guard = guard_directory(a.path(), version)?;
        check_shell_merge_source(a.path(), version)?;
        drop(_guard);
        let paths = [a.path().join("結合元"), b.path().join("結合元")];
        let mut steps = Vec::new();
        for (index, path) in paths.iter().enumerate() {
            let directory = create_directory(path)?;
            set_created(
                &directory,
                132_314_950_000_000_000 + index as u64 * 10_000_000,
            )?;
            let version = Version::inspect(&directory)?;
            let access = Access::read(&directory)?
                .ok_or_else(|| io::Error::other("継承を確認できません"))?;
            drop(directory);
            let step = Step::remove_merged(path, version)?.ok_or_else(changed)?;
            steps.push((step, version.created, access));
        }
        assert!(steps[0].2 != steps[1].2, "2か所で継承した権限が同一です");
        for (index, (step, created, access)) in steps.iter().enumerate() {
            let other = &steps[1 - index].2;
            let path = &paths[index];
            assert!(step.replay_merged(false, other).is_err());
            assert!(!path.try_exists()?);
            let restored = step.execute(false, &mut Guards::default())?;
            let version = Version::read(path)?;
            assert_eq!(version.created, *created);
            access.verify(&open_source(path, version)?)?;
            assert!(restored.replay_merged(true, other).is_err());
            assert!(path.is_dir());
            restored.execute(true, &mut Guards::default())?;
            assert!(!path.try_exists()?);
        }
        Ok(())
    }

    // 通常版の転送プランと操作結果メッセージを使う、専用スクリプト向けの結合試験。
    #[cfg(not(feature = "gpui"))]
    #[test]
    #[ignore = "scripts/Test-MergedPermissions.ps1 で異なる継承元を用意する"]
    fn moved_inherited_acl_survives_merge_and_undo() -> io::Result<()> {
        use crate::{app::Message, transfer::Plan};
        let protected = tempfile::tempdir_in(
            std::env::var_os("FAST_EXPLORER_TEST_INHERITANCE")
                .ok_or_else(|| io::Error::other("専用の継承元が必要です"))?,
        )?;
        let normal = tempfile::tempdir_in(std::env::current_dir()?.join("target"))?;
        // 以前の親の権限を維持している場合と、現在の親から継承した場合の両方を実際に結合する。
        for moved in [true, false] {
            let local = tempfile::tempdir_in(normal.path())?;
            let source = local.path().join("資料");
            let original = if moved {
                protected.path().join("別の親")
            } else {
                source.clone()
            };
            fs::create_dir(&original)?;
            if moved {
                fs::rename(&original, &source)?;
            }
            let saved = Version::read(&source)?;
            let acl = Access::read(&open_source(&source, saved)?)?.ok_or_else(changed)?;
            assert_eq!(acl.inheritable_at(&source)?, !moved);
            assert_eq!(check_shell_merge_source(&source, saved).is_ok(), !moved);
            let destination = local.path().join("先");
            let target = destination.join("資料");
            let sub = source.join("下位");
            fs::create_dir_all(target.join("下位"))?;
            fs::create_dir(&sub)?;
            let input = sub.join("移動.txt");
            let output = target.join("下位").join("移動.txt");
            fs::write(&input, "今回の内容")?;
            let keep = target.join("既存.txt");
            fs::write(&keep, "保護")?;
            let plan = Plan::new(vec![source.clone()], destination, true, None);
            let Message::DropDone(done) = plan.start(true) else {
                panic!("転送結果がありません")
            };
            assert!(done.result.is_ok(), "{:?}", done.result);
            let mut history = done.history.clone();
            assert_eq!(history.len(), if moved { 2 } else { 3 });
            for redo in [false, true, false] {
                if !redo {
                    assert_eq!(source.try_exists()?, moved);
                    assert_eq!(fs::read_to_string(&output)?, "今回の内容");
                }
                let report = replay(&history, redo);
                assert_eq!(report.done.len(), history.len(), "{}", report.note());
                history = report.done;
                if !redo {
                    let now = Version::read(&source)?;
                    if moved {
                        assert!(saved.same_directory(now));
                    }
                    acl.verify(&open_source(&source, now)?)?;
                    assert_eq!(fs::read_to_string(&input)?, "今回の内容");
                    assert!(!output.try_exists()?);
                }
                assert_eq!(fs::read_to_string(&keep)?, "保護");
            }
        }
        Ok(())
    }

    #[test]
    fn mismatched_permissions_refuse_both_restoration_and_cleanup() -> io::Result<()> {
        let dir = tempfile::tempdir_in(std::env::current_dir()?.join("target"))?;
        let path = dir.path().join("元");
        fs::create_dir(&path)?;
        let step = Step::remove_merged(&path, Version::read(&path)?)?
            .ok_or_else(|| io::Error::other("結合元のアクセス権を記録できません"))?;
        // 実際のアクセス権は変更せず、保存した照合データだけ異なる状態にする。
        let mismatch = Access(Vec::new());
        assert!(step.replay_merged(false, &mismatch).is_err());
        assert!(!path.exists());
        let restored = step.execute(false, &mut Guards::default())?;
        assert!(restored.replay_merged(true, &mismatch).is_err());
        assert!(path.is_dir());
        fs::write(path.join("追加"), "保持")?;
        assert!(restored.execute(true, &mut Guards::default()).is_err());
        assert_eq!(fs::read_to_string(path.join("追加"))?, "保持");
        Ok(())
    }
}
