// 実際の WPF 版のアセンブリを参照する。アプリの既定プロファイルを開かない。
using System.Diagnostics;
using System.IO;
using System.Reflection;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json.Nodes;
using FastExplorer.Services;
using FastExplorer.Models;
using FastExplorer.Data;
using Microsoft.Data.Sqlite;

string root = Environment.GetEnvironmentVariable("FAST_EXPLORER_SETTINGS_DIR") ?? throw new Exception();
if (!Path.IsPathFullyQualified(root) || !File.Exists(Path.Combine(root, ".interop-test"))) throw new Exception("test profile required");
string path = Path.Combine(root, "window_settings.json");
string folder = Path.Combine(root, "日本語😀");
string db = Path.Combine(root, "data.db");
Directory.CreateDirectory(folder);
void Check(bool result) { if (!result) throw new Exception("Interop assertion failed in " + args[0]); }
if (args[0] == "favorites")
{
    // 通常プロファイルに接続し得る旧版は FavoriteService を生成する前に止める。
    var persistence = typeof(FavoriteService).Assembly.GetType("FastExplorer.Services.SharedPersistence");
    Check(persistence?.GetProperty("DirectoryPath", BindingFlags.Static | BindingFlags.NonPublic)?.GetValue(null) as string == root);
    Check(File.Exists(Path.Combine(root, "favorites.json")));
    var favorites = new FavoriteService();
    var list = favorites.GetFavorites();
    Check(list.Count == 5 && list.Select(f => f.Id).Distinct().Count() == 5);
    Check(list[1].Name == "資料" && list[2].Name == "作業" && list[3].Name == "後発");
    Console.WriteLine("loaded");
    Check(Console.ReadLine() == "renamed");

    // Rust の改名より古い一覧からピン留め・解除を保存する。
    favorites.SetPinned(list[1].Id, true);
    favorites.SetPinned(list[2].Id, true);
    favorites.RemoveFavorite(list[4].Id);
    var reloaded = new FavoriteService();
    var later = reloaded.GetFavorites()[3];
    Check(later.Name == "後発更新" && later.Id != "B");
    reloaded.SetPinned(later.Id, true);
    Console.WriteLine("saved");
    Check(Console.ReadLine() == "verify");
    var final = new FavoriteService().GetFavorites();
    Check(final.Count == 4 && final.Skip(1).All(f => f.IsPinned));
    Check(final[1].Name == "資料更新" && final[2].Name == "作業更新" && final[3].Name == "後発更新");
    return;
}
WindowSettingsService Service() => (WindowSettingsService)Activator.CreateInstance(typeof(WindowSettingsService),
    BindingFlags.Instance | BindingFlags.NonPublic, null, [path,null], null)!;
async Task<SqliteConnection> Open(bool create = false)
{
    var c = new SqliteConnection(new SqliteConnectionStringBuilder {DataSource=db,DefaultTimeout=3,Pooling=false,ForeignKeys=true}.ToString());
    await c.OpenAsync();
    if (create)
    {
        var bootstrap = typeof(DbInitializer).Assembly.GetType("FastExplorer.Data.DbBootstrapper")!;
        await (Task)bootstrap.GetMethod("EnsureDatabaseAsync")!.Invoke(null,[c,"FastExplorer","1.0.0",CancellationToken.None])!;
    }
    return c;
}
string? Sql(SqliteConnection c,string sql) {using var cmd=c.CreateCommand();cmd.CommandText=sql;return cmd.ExecuteScalar()?.ToString();}
void Integrity(SqliteConnection c){Check(Sql(c,"PRAGMA integrity_check")=="ok" && Sql(c,"PRAGMA foreign_key_check")==null && Sql(c,"SELECT value FROM meta WHERE key='schema_version'")=="1");}
void CheckWidth()
{
    using var widths = new SqliteConnection(new SqliteConnectionStringBuilder
    {
        DataSource = Path.Combine(root, "folder_column_widths.db"), Mode = SqliteOpenMode.ReadOnly
    }.ToString());
    widths.Open();
    Check(Convert.ToDouble(Sql(widths, "SELECT width FROM folder_column_widths WHERE column_id='Name'")) == 321);
    Check(Sql(widths, "PRAGMA integrity_check") == "ok");
}
var service=Service();
var s=service.GetSettings();
switch(args[0])
{
    case "create":
    {
        s.Theme="Dark"; s.DisplayDensity=DisplayDensity.Comfortable;s.KeepRunningInBackground=true;
        s.TabDisplayMode=TabDisplayMode.Side;
        s.IsSplitPaneEnabled=true; s.LeftPaneTabPaths=[folder,""];s.LeftPaneTabLocks=[true,false];
        s.LeftPaneTabGroupIds=[null,"α"];s.SelectedLeftPaneTabIndex=1;
        s.LeftPaneTabGroups=[new(){Id="α",Header="作業😀",Color="#FF0066FF",IsExpanded=false}];
        s.RightPaneTabPaths=[folder,folder];s.RightPaneTabLocks=[false,false];
        service.SaveSettings(s);
        var json=JsonNode.Parse(File.ReadAllText(path))!;
        json["future"]=JsonNode.Parse("""{"nested":{"array":[true,null,5]}}""");
        json["LeftPaneTabGroups"]![0]!["extra"]="保持";
        File.WriteAllText(path,json.ToJsonString());
        string fav=Path.Combine(root,"favorites.json");
        File.WriteAllText(fav,"[]");
        Check(typeof(WindowSettingsService).Assembly.GetType("FastExplorer.Services.SharedPersistence")!=null);
        new FavoriteService().AddFavorite("WPF",folder);
        using var c=await Open(true);
        string key=await TagKeysRepository.CreateTagKeyAsync(c,"CSharp","#0055FF",77);
        await TagAssignmentsRepository.AssignTagAsync(c,folder,key);
        Integrity(c);break;
    }
    case "verify":
    {
        Check(s.Theme=="Light" && s.LeftPaneTabGroups.Single().Header=="Rust改名" && s.RightPaneTabPaths.Count==1 && s.LeftPaneTabLocks[0]);
        s.LeftPaneTabGroups[0].IsExpanded=true;
        s.LanguageCode="en-US";service.SaveSettings(s);
        var json=JsonNode.Parse(File.ReadAllText(path))!;
        Check(json["future"]!["nested"]!["array"]![2]!.GetValue<int>()==5 && json["LeftPaneTabGroups"]![0]!["extra"]!.ToString()=="保持");
        var fav=JsonNode.Parse(File.ReadAllText(Path.Combine(root,"favorites.json")))!;
        Check(fav[0]!["Name"]!.ToString()=="Rust");
        using var c=await Open();
        Check(Sql(c,"SELECT display_name FROM tag_keys WHERE key='csharp'")=="Rust更新");
        Check((await TagAssignmentsRepository.GetTagsForPathAsync(c,folder)).Count==2);
        Integrity(c);
        CheckWidth();
        break;
    }
    case "reverse":
    {
        Check(s.Theme=="Dark" && s.TabGroups.Single().Header=="共同" && s.TabLocks.Single());
        s.TabGroups[0].Header="C#再編集";s.Theme="Light";service.SaveSettings(s);
        using var c=await Open(true);
        Check((await TagAssignmentsRepository.GetTagsForPathAsync(c,folder)).Count==1);
        await TagKeysRepository.UpdateTagKeyAsync(c,"rust新規","CSharp更新","#008877",27);
        Integrity(c);break;
    }
    case "baseline-read":
    {
        // 更新前のアセンブリには検証用パスの切り替え機能がない。明示パスの読み取りだけを行う。
        Check(s.Theme=="Dark" && s.TabGroups.Single().Header=="共同" && s.TabLocks.Single());
        using var c=await Open();
        Integrity(c);
        Check((await TagAssignmentsRepository.GetTagsForPathAsync(c,folder)).Count==1);
        break;
    }
    case "queue":
    {
        // 別スレッドが設定 Mutex を持つ間にも、WPF スレッドは次の入力に戻れることを確認する。
        using var gate=new Mutex(false,@"Local\FastExplorer.SettingsWrite."+Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(Path.GetFullPath(path).ToUpperInvariant()))));
        gate.WaitOne();
        Exception? error = null;
        long elapsed = -1;
        var ui = new Thread(() =>
        {
            try
            {
                _ = new FastExplorer.App();
                var clock = Stopwatch.StartNew();
                s.Theme = "Dark";
                service.SaveSettings(s);
                s.LanguageCode = "ko-KR";
                service.SaveSettings(s);
                elapsed = clock.ElapsedMilliseconds;
            }
            catch(Exception ex) { error=ex; }
        });
        ui.SetApartmentState(ApartmentState.STA);
        ui.Start();
        try
        {
            Check(ui.Join(1800));
            if (error != null) throw error;
            Check(File.ReadAllText(path)=="{}");
        }
        finally {gate.ReleaseMutex();}
        var persistence=typeof(WindowSettingsService).Assembly.GetType("FastExplorer.Services.SharedPersistence")!;
        persistence.GetMethod("Flush",BindingFlags.NonPublic|BindingFlags.Static)!.Invoke(null,null);
        var latest = Service().GetSettings();
        Check(latest.Theme=="Dark" && latest.LanguageCode=="ko-KR");
        Console.WriteLine($"queued-ms,{elapsed}");
        break;
    }
    case "schema":
    {
        // 両版で別々に作成した DB の全ユーザー定義オブジェクトを照合する。
        using var c = await Open();
        Check(Sql(c, "PRAGMA journal_mode") == "wal");
        Integrity(c);
        using var cmd = c.CreateCommand();
        cmd.CommandText = "SELECT type,name,sql FROM sqlite_master WHERE name NOT LIKE 'sqlite_%' ORDER BY type,name";
        using var rows = cmd.ExecuteReader();
        var schema = new List<string>();
        while (rows.Read())
        {
            var sql = System.Text.RegularExpressions.Regex.Replace(rows.GetString(2), @"\s+", " ");
            schema.Add($"{rows.GetString(0)}/{rows.GetString(1)} {sql}");
        }
        Check(schema.Count > 0);
        File.WriteAllLines(Path.Combine(root, "schema.txt"), schema);
        break;
    }
    case "race":
    {
        File.WriteAllText(Path.Combine(root,"csharp.ready"),"");
        Check(SpinWait.SpinUntil(()=>File.Exists(Path.Combine(root,"rust.ready")),15000));
        s.LanguageCode="ko-KR";
        s.QuickAccessFolderUsages = [new() {Path=folder, AccessCount=2, LastAccessedUtcTicks=DateTime.UtcNow.Ticks}];
        service.SaveSettings(s);
        using var c=await Open(true);
        await TagKeysRepository.CreateTagKeyAsync(c,"同時追加","#123456",74);
        break;
    }
    case "race-check":
    {
        using var c=await Open();
        Check(s.LanguageCode=="ko-KR" && s.IsTouchpadHistorySwipeEnabled);
        Check(s.QuickAccessFolderUsages.Single().AccessCount == 3);
        Check(Sql(c,"SELECT count(*) FROM tag_keys WHERE display_name IN ('同時追加','Rust新規')")=="2");
        Integrity(c);break;
    }
    case "abandon":
    case "block":
    {
        using var c=await Open(true);
        using var tx=c.BeginTransaction();
        using var cmd=c.CreateCommand();cmd.Transaction=tx;cmd.CommandText="UPDATE tag_keys SET display_name='uncommitted' WHERE key='home'";cmd.ExecuteNonQuery();
        using var gate=new Mutex(false,@"Local\FastExplorer.SettingsWrite."+Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(Path.GetFullPath(path).ToUpperInvariant()))));
        gate.WaitOne();
        File.WriteAllText(path+".tmp."+Guid.NewGuid().ToString("N"),"{");
        File.WriteAllText(Path.Combine(root,"holding"),"");
        // ロック中に相手が必要な処理へ到達したことを確認してから終了・解放する。
        var signal = args[0] == "abandon" ? "recovering" : "release";
        Check(SpinWait.SpinUntil(() => File.Exists(Path.Combine(root, signal)), 20000));
        if (args[0] == "abandon") Environment.Exit(42);
        gate.ReleaseMutex();
        tx.Rollback();
        break;
    }
    case "recovered":
    {
        using var c=await Open();
        Integrity(c);Check(Sql(c,"SELECT display_name FROM tag_keys WHERE key='home'")=="Home" && s.IsTouchpadHistorySwipeEnabled);
        Check(Sql(c, "SELECT count(*) FROM tag_keys WHERE display_name='Rust新規'") == "1");
        Check((await TagAssignmentsRepository.GetTagsForPathAsync(c, folder)).Count == 1);
        break;
    }
    case "wpf-blocked":
    {
        using var c = await Open();
        Check(Sql(c, "SELECT display_name FROM tag_keys WHERE key='rust新規'") == "Rust新規");
        // ここだけテスト用接続の期限を短縮。書き込み失敗時に一部だけ反映されないことも検査する。
        c.DefaultTimeout = 1;
        try
        {
            await TagKeysRepository.CreateTagKeyAsync(c, "WPF追加", "#123456", 74);
            throw new Exception("Rustの書き込み中にWPFから保存できてしまいました");
        }
        catch (SqliteException ex) when (ex.SqliteErrorCode == 5) { } // SQLITE_BUSY
        Check(Sql(c, "SELECT count(*) FROM tag_keys WHERE display_name='WPF追加'") == "0");
        File.WriteAllText(Path.Combine(root, "release"), "");
        c.DefaultTimeout = 3;
        await TagKeysRepository.CreateTagKeyAsync(c, "WPF追加", "#123456", 74);
        break;
    }
    case "released":
    case "after-wpf":
    case "after-rust":
    {
        using var c = await Open();
        Check(Sql(c, "PRAGMA journal_mode") == "wal");
        Integrity(c);
        Check(Sql(c, "SELECT display_name FROM tag_keys WHERE key='home'") == "Home");
        Check(Sql(c, "SELECT display_name FROM tag_keys WHERE key='rust新規'") ==
              (args[0] == "released" ? "Rust新規" : "Rust確定"));
        Check(Sql(c, "SELECT count(*) FROM tag_keys WHERE display_name='WPF追加'") ==
              (args[0] == "after-wpf" ? "1" : "0"));
        Check(Sql(c, "SELECT count(*) FROM tag_keys WHERE display_name='古い編集'") == "0");
        Check((await TagAssignmentsRepository.GetTagsForPathAsync(c, folder)).Count == 1);
        CheckWidth();
        break;
    }
    case "claim":
    case "deny":
    case "ready":
    {
        // 製品版の待機枠だけを使用する。テストのために本物のWPF版を閉じない。
        var lease = typeof(WindowSettingsService).Assembly.GetType("FastExplorer.Services.StandbyLease")!;
        var flags = BindingFlags.Static|BindingFlags.NonPublic;
        if (args[0]=="ready") {lease.GetMethod("Ready",flags)!.Invoke(null,null);break;}
        using var retire = new ManualResetEventSlim();
        Action<object> signal = _ => retire.Set();
        using var owner=(IDisposable?)lease.GetMethod("Claim",flags)!.Invoke(null,[signal]);
        if(args[0]=="deny"){Check(owner==null);break;}
        Check(owner!=null);
        File.WriteAllText(Path.Combine(root,"holding"),"");
        Check(retire.Wait(12000));
        break;
    }
    case "bench":
    {
        using var c=await Open(true);
        Console.WriteLine("SQLite "+Sql(c,"SELECT sqlite_version()")+" "+Sql(c,"SELECT group_concat(compile_options) FROM pragma_compile_options"));
        for(int i=0;i<11;i++)
        {
            var clock=Stopwatch.StartNew();
            var store=Service();var prefs=store.GetSettings();
            long load=clock.Elapsed.Ticks;
            _=prefs.TabPaths.Count;
            long session=clock.Elapsed.Ticks;
            prefs.IsTouchpadHistorySwipeEnabled=!prefs.IsTouchpadHistorySwipeEnabled;
            store.SaveSettings(prefs);long save=clock.Elapsed.Ticks;
            _=await TagAssignmentsRepository.GetTagsForPathAsync(c,folder);long read=clock.Elapsed.Ticks;
            if(i%2==0)await TagAssignmentsRepository.AssignTagAsync(c,folder,"home");
            else await TagAssignmentsRepository.UnassignTagAsync(c,folder,"home");
            long written=clock.Elapsed.Ticks;
            if(i>0)Console.WriteLine($"sample,WPF,{load/10},{(session-load)/10},{(save-session)/10},{(read-save)/10},{(written-read)/10}");
        }
        break;
    }
    default:throw new ArgumentException();
}
