using System;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Windows.Forms;
using Microsoft.Web.WebView2.Core;
using Microsoft.Web.WebView2.WinForms;

// Local, offline smoke test. No Bluetooth or native command handler.
class SharedControls : Form
{
    readonly WebView2 browser = new WebView2 { Dock = DockStyle.Fill };
    readonly Stopwatch clock = Stopwatch.StartNew();

    [STAThread]
    static void Main()
    {
        Application.EnableVisualStyles();
        Application.Run(new SharedControls());
    }

    protected override async void OnLoad(EventArgs e)
    {
        base.OnLoad(e);
        try
        {
            Width = 1120;
            Height = 820;
            Controls.Add(browser);
            var root = Path.GetFullPath("Kuba-Control-Android/app/build/intermediates/assets/debug/mergeDebugAssets");
            if (!File.Exists(Path.Combine(root, "cuba_v4/index.html"))) throw new IOException("Build the Android assets first.");
            var env = await CoreWebView2Environment.CreateAsync(null, Path.Combine(Path.GetTempPath(), "kuba-ui-test-profile"));
            await browser.EnsureCoreWebView2Async(env);
            var web = browser.CoreWebView2;
            web.SetVirtualHostNameToFolderMapping("kuba.test", root, CoreWebView2HostResourceAccessKind.Deny);
            web.NavigationStarting += (source, nav) => nav.Cancel = nav.Uri != "https://kuba.test/cuba_v4/index.html";
            web.NewWindowRequested += (source, request) => request.Handled = true;
            await web.AddScriptToExecuteOnDocumentCreatedAsync(
                "window.calls=[];window.KubaNative={language:()=>'" +
                (Environment.GetEnvironmentVariable("KUBA_LANG") == "en" ? "en" : "pt-BR") +
                "',send:p=>calls.push(JSON.parse(p))};");
            web.NavigationCompleted += async (source, nav) => {
                try
                {
                    if (!nav.IsSuccess) throw new IOException(nav.WebErrorStatus.ToString());
                    var result = await web.ExecuteScriptAsync(@"(()=>{
                      kubaUpdate({connected:true,controlsReady:true,gains:{anc:-18,trans:-6},mode:'normal',battery:80});
                      document.querySelector('[data-mode=anc]').click();
                      document.querySelector('[data-limit=""-30""]').click();
                      document.getElementById('apply').click();
                      kubaUpdate({connected:false,controlsReady:false});
                      return calls[0].value==='anc' && calls[1].value.trans===-30 &&
                        document.getElementById('apply').disabled &&
                        document.documentElement.scrollWidth<=innerWidth;
                    })()");
                    if (result != "true") throw new InvalidOperationException("Control test failed: " + result);
                    Console.WriteLine("ready_ms=" + clock.ElapsedMilliseconds);
                    await System.Threading.Tasks.Task.Delay(2000);
                    var processes = env.GetProcessInfos().Select(info => Process.GetProcessById(info.ProcessId)).ToList();
                    processes.Add(Process.GetCurrentProcess());
                    var cpu = processes.Sum(proc => proc.TotalProcessorTime.TotalMilliseconds);
                    await System.Threading.Tasks.Task.Delay(3000);
                    Console.WriteLine("private_mb={0:F1} cpu_ms={1:F1} processes={2}",
                        processes.Sum(proc => {proc.Refresh(); return proc.PrivateMemorySize64;}) / 1048576.0,
                        processes.Sum(proc => proc.TotalProcessorTime.TotalMilliseconds) - cpu, processes.Count);
                    Close();
                }
                catch (Exception error) { Fail(error); }
            };
            web.Navigate("https://kuba.test/cuba_v4/index.html");
        }
        catch (Exception error) { Fail(error); }
    }

    void Fail(Exception error)
    {
        Console.Error.WriteLine(error);
        Environment.ExitCode = 1;
        Close();
    }
}
