using System;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Net;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text;
using System.Windows.Forms;
using Microsoft.Win32;
using System.IO.Compression;
using System.Reflection;

class OmniWindows {
 const string Name="Omni Explorer", Exe=Name+".exe";
 const string Reg=@"Software\Microsoft\Windows\CurrentVersion\Uninstall\OmniExplorer";
 static string Folder=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"Programs",Name);
 static string Bin=Path.Combine(Folder,Exe);
 static string[] Files={Exe,"OmniTools.exe","rclone.exe","privacy.txt","terms.txt","LICENSE","README.md","THIRD-PARTY-NOTICES.txt","logo.png","google-desktop.json"};
 static bool Ask(string s){return MessageBox.Show(s,Name,MessageBoxButtons.YesNo,MessageBoxIcon.Question)==DialogResult.Yes;}
 static void Tell(string s){MessageBox.Show(s,Name);}
 static string Temp(){return Directory.CreateDirectory(Path.Combine(Path.GetTempPath(),"Omni-"+Guid.NewGuid().ToString("N"))).FullName;}
 static void Shortcuts(bool install){
  foreach(var location in new[]{Environment.SpecialFolder.DesktopDirectory,Environment.SpecialFolder.Programs}){
   var path=Path.Combine(Environment.GetFolderPath(location),Name+".lnk");
   if(!install && !File.Exists(path))continue;
   dynamic shell=Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell"));
   dynamic shortcut=shell.CreateShortcut(path);
   if(File.Exists(path) && !String.Equals(shortcut.TargetPath,Bin,StringComparison.OrdinalIgnoreCase))continue;
   if(!install){File.Delete(path);continue;}
   shortcut.TargetPath=Bin;shortcut.WorkingDirectory=Folder;shortcut.IconLocation=Bin+",0";shortcut.Save();
  }
 }
 static void CheckClosed(){
  foreach(var p in Process.GetProcessesByName(Name))
   if(String.Equals(p.MainModule.FileName,Bin,StringComparison.OrdinalIgnoreCase))
    throw new Exception("Close Omni Explorer, including the tray window, and try again.");
 }
#if SETUP
 static void Install(bool silent=false){
  if(!silent && !Ask("Install or update Omni Explorer "+Release.Number+" for your Windows account?\n\n"+Folder+"\n\nIncludes desktop and Start menu shortcuts."))return;
  CheckClosed();
  Directory.CreateDirectory(Folder);
  var stage=Directory.CreateDirectory(Path.Combine(Folder,Guid.NewGuid().ToString("N"))).FullName;
  var backup=Directory.CreateDirectory(Path.Combine(stage,"old")).FullName;
  using(var archive=new ZipArchive(Assembly.GetExecutingAssembly().GetManifestResourceStream("payload"))){
   foreach(var entry in archive.Entries){
    if(String.IsNullOrEmpty(entry.Name))continue;
    var norm=entry.FullName.Replace('\\','/');
    var slash=norm.IndexOf('/');
    var rel=norm.StartsWith("Omni Explorer "+Release.Number+" Preview/",StringComparison.OrdinalIgnoreCase)
     ? norm.Substring(slash+1) : norm;
    if(Array.Exists(rel.Split('/'),part=>part==".." || part==".") || Path.IsPathRooted(rel) || rel.Contains(":"))continue;
     if(Array.Exists(Files,f=>String.Equals(f,rel,StringComparison.OrdinalIgnoreCase)) || rel.StartsWith("DriveLink/",StringComparison.OrdinalIgnoreCase) || rel.StartsWith("chrome-extension/",StringComparison.OrdinalIgnoreCase)){
     var target=Path.Combine(stage,rel.Replace('/',Path.DirectorySeparatorChar));
     Directory.CreateDirectory(Path.GetDirectoryName(target));
     entry.ExtractToFile(target,true);
    }
   }
  }
  var replaced=new System.Collections.Generic.List<string>();
  var stageItems=new System.Collections.Generic.List<string>(Files);
  foreach(var extra in new[]{"DriveLink","chrome-extension"}){
   var extraStage=Path.Combine(stage,extra);
   if(Directory.Exists(extraStage)){
    foreach(var f in Directory.GetFiles(extraStage,"*",SearchOption.AllDirectories))
     stageItems.Add(f.Substring(stage.Length+1));
   }
  }
  try{
   foreach(var rel in stageItems){
    var dest=Path.Combine(Folder,rel);
    var src=Path.Combine(stage,rel);
    if(!File.Exists(src))continue;
    Directory.CreateDirectory(Path.GetDirectoryName(dest));
    if(File.Exists(dest)){
     var bkp=Path.Combine(backup,rel);
     Directory.CreateDirectory(Path.GetDirectoryName(bkp));
     File.Move(dest,bkp);
    }
    replaced.Add(rel);
    File.Move(src,dest);
   }
  }catch{
   foreach(var rel in replaced){
    var dest=Path.Combine(Folder,rel);
    var bkp=Path.Combine(backup,rel);
    if(!File.Exists(Path.Combine(stage,rel)) && File.Exists(dest))File.Delete(dest);
    if(File.Exists(bkp)){
     Directory.CreateDirectory(Path.GetDirectoryName(dest));
     File.Move(bkp,dest);
    }
   }
   throw;
  }
  Directory.Delete(stage,true);
  using(var key=Registry.CurrentUser.CreateSubKey(Reg)){
   key.SetValue("DisplayName",Name);key.SetValue("DisplayVersion",Release.Number);
   key.SetValue("DisplayIcon",Bin);
   key.SetValue("UninstallString","\""+Path.Combine(Folder,"OmniTools.exe")+"\" uninstall");
  }
  Shortcuts(true);
  Process.Start(Bin);
  if(File.Exists(Path.Combine(Folder,"chrome-extension","manifest.json"))){
   if(!silent || Ask("Set up the included Chrome extension now?")){
    Process.Start(Path.Combine(Folder,"OmniTools.exe"),"chrome-setup");
   }
  }
 }
#else
 [DllImport("user32.dll")] static extern bool ShowWindowAsync(IntPtr hwnd,int n);
 [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr hwnd);
 [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
 static void ChromeSetup(){
  var extension=Path.Combine(Folder,"chrome-extension");
  if(!File.Exists(Path.Combine(extension,"manifest.json")))throw new Exception("Reinstall Omni Explorer to restore the bundled Chrome extension.");
  Tell("Chrome extension setup\n\n1. Enable Developer mode.\n2. Click Load unpacked.\n3. Select this folder:\n\n"+extension+"\n\nChrome requires this confirmation once per browser profile.");
  var chrome=Array.Find(new[]{
   Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles),@"Google\Chrome\Application\chrome.exe"),
   Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFilesX86),@"Google\Chrome\Application\chrome.exe"),
   Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),@"Google\Chrome\Application\chrome.exe")
  },File.Exists);
  if(chrome!=null)Process.Start(chrome,"chrome://extensions/");
  Process.Start("explorer.exe","/select,\""+extension+"\"");
 }
 static void Tray(Process app){
  var h=app.MainWindowHandle;
  if(h==IntPtr.Zero)throw new Exception("Could not locate the Omni window. Please retry.");
  using(var icon=new NotifyIcon())
  using(var timer=new Timer()){
   icon.Icon=Icon.ExtractAssociatedIcon(app.MainModule.FileName);
   icon.Text="Omni Explorer · Click to restore";
   icon.MouseClick+=delegate {Application.ExitThread();};
   timer.Interval=1000;
   timer.Tick+=delegate {if(app.HasExited || IsWindowVisible(h))Application.ExitThread();};
   timer.Start();icon.Visible=true;
   try{ShowWindowAsync(h,0);Application.Run();}
   finally{icon.Visible=false;if(!app.HasExited){ShowWindowAsync(h,5);SetForegroundWindow(h);}}
  }
 }
 static void Update(bool silent,Process app){
  const string url="https://omni-explorer.web.app/downloads/";
  ServicePointManager.SecurityProtocol=SecurityProtocolType.Tls12;
  using(var web=new WebClient()){
   var bits=Encoding.ASCII.GetString(web.DownloadData(url+"latest.txt")).Trim().Split('|');
   using(var rsa=new RSACryptoServiceProvider()){
    rsa.PersistKeyInCsp=false;
    rsa.FromXmlString(Release.Key);
    if(bits.Length!=3 || !rsa.VerifyData(Encoding.ASCII.GetBytes(bits[0]+"|"+bits[1]),"SHA256",Convert.FromBase64String(bits[2])))
     throw new Exception("Release signature failed.");
   }
   var version=new Version(bits[0]);
   if(version<=new Version(Release.Number)){if(!silent)Tell("You're up to date. Version "+Release.Number);return;}
   if(!Ask("Download Omni Explorer "+version+" and open Windows setup when you exit? Portable copies stay in their original folder."))return;
   var file=Path.Combine(Temp(),"Omni-Setup.exe");
   string package=file+".zip";
   web.DownloadFile(url+"Omni-Explorer-"+version+"-Setup.zip",package);
   using(var archive=ZipFile.OpenRead(package)){
    var entry=archive.GetEntry("Omni-Explorer-"+version+"-Setup.exe");
    if(entry==null || entry.Length>268435456)throw new Exception("Invalid update package.");
    entry.ExtractToFile(file);
   }
   File.Delete(package);
   using(var sha=SHA256.Create())
   using(var stream=File.OpenRead(file))
    if(BitConverter.ToString(sha.ComputeHash(stream)).Replace("-","")!=bits[1])throw new Exception("Download verification failed.");
   Tell("Update ready. Exit Omni Explorer when you're ready to install.");

   app.WaitForExit();
   using(var sha=SHA256.Create())
   using(var stream=File.OpenRead(file)){
    if(BitConverter.ToString(sha.ComputeHash(stream)).Replace("-","")!=bits[1])throw new Exception("Download changed.");
   Process.Start(file,"--update");
   }
  }
 }
#endif
 [STAThread] static void Main(string[] args){
  try{
#if SETUP
   Install(args.Length>0 && args[0]=="--update");
#else
   if(args.Length==0)return;
   if(args[0]=="chrome-setup"){ChromeSetup();return;}
   if(args[0]=="notify"){
    using(var icon=new NotifyIcon())
    using(var timer=new Timer()){
     icon.Icon=Icon.ExtractAssociatedIcon(Bin);
     icon.Text="Omni Explorer";
     icon.BalloonTipTitle="Download completed";
     icon.BalloonTipText=args.Length>1?args[1]:"Your download is ready.";
     icon.BalloonTipIcon=ToolTipIcon.Info;
     icon.BalloonTipClicked+=delegate {Process.Start(Bin);Application.ExitThread();};
     timer.Interval=12000;
     timer.Tick+=delegate {Application.ExitThread();};
     icon.Visible=true;timer.Start();icon.ShowBalloonTip(10000);
     try{Application.Run();}finally{icon.Visible=false;}
    }
    return;
   }
   if(args[0]=="uninstall"){
    
    CheckClosed();
    string tool=Path.Combine(Temp(),"Remove.exe");
    File.Copy(Application.ExecutablePath,tool);
    Process.Start(tool,"remove "+Process.GetCurrentProcess().Id);return;
   }
   if(args[0]=="remove"){
    try{Process.GetProcessById(int.Parse(args[1])).WaitForExit();}catch(ArgumentException){}
    if(!Ask("Uninstall Omni Explorer? Your files, saved accounts and queue will remain on this PC."))return; CheckClosed();Shortcuts(false);
    foreach(var f in Files){var fp=Path.Combine(Folder,f);if(File.Exists(fp))File.Delete(fp);}
    var dl=Path.Combine(Folder,"DriveLink");if(Directory.Exists(dl))Directory.Delete(dl,true);
    Registry.CurrentUser.DeleteSubKeyTree(Reg,false);
    if(Directory.GetFileSystemEntries(Folder).Length==0)Directory.Delete(Folder);
    Tell("Omni Explorer was removed.");return;
   }
   var app=Process.GetProcessById(int.Parse(args[1]));
   if(args[0]=="tray")Tray(app);
   else Update(args[0]=="auto",app);
#endif
  }catch(Exception e){if(args.Length==0 || args[0]!="auto")Tell(e.Message);}
 }
}
