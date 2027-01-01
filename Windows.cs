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
 static Form SetupForm(string title,string description){
  var form=new Form{
   Text=Name+" "+Release.Number+" Setup",ClientSize=new Size(640,440),
   StartPosition=FormStartPosition.CenterScreen,FormBorderStyle=FormBorderStyle.FixedDialog,
   MaximizeBox=false,MinimizeBox=false,BackColor=Color.FromArgb(25,34,41),
   ForeColor=Color.FromArgb(236,244,247),Font=new Font("Segoe UI",10),
   AutoScaleMode=AutoScaleMode.Dpi
  };
  try{form.Icon=Icon.ExtractAssociatedIcon(Application.ExecutablePath);}catch{}
  var brand=new Label{Text="OMNI EXPLORER   /   "+Release.Number,Location=new Point(30,25),Size=new Size(570,24),ForeColor=Color.FromArgb(91,222,203)};
  var heading=new Label{Text=title,Location=new Point(30,65),Size=new Size(580,40),Font=new Font("Segoe UI Semibold",21)};
  var body=new Label{Text=description,Location=new Point(32,118),Size=new Size(575,105)};
  form.Controls.AddRange(new Control[]{brand,heading,body});
  return form;
 }
 static Button SetupButton(Form form,string text,int x,int y,int width){
  var button=new Button{Text=text,Location=new Point(x,y),Size=new Size(width,38),
   FlatStyle=FlatStyle.Flat,BackColor=Color.FromArgb(47,70,78),ForeColor=Color.White};
  button.FlatAppearance.BorderColor=Color.FromArgb(80,112,121);
  form.Controls.Add(button);
  return button;
 }
 static TextBox PathField(Form form,string path,int y){
  var field=new TextBox{Text=path,ReadOnly=true,Location=new Point(32,y),Size=new Size(576,30),
   BackColor=Color.FromArgb(36,48,56),ForeColor=Color.White,BorderStyle=BorderStyle.FixedSingle};
  form.Controls.Add(field);
  return field;
 }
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

 }
 static void Installer(){
  using(var form=SetupForm("Set up your workspace",
   "Install Omni Explorer for your Windows account.\nIncludes desktop and Start menu shortcuts, Google sign-in,\nand the optional Chrome extension.")){
   PathField(form,Folder,234);
   var chrome=new CheckBox{Text="Help me set up the Chrome extension after installation",Checked=true,
    Location=new Point(32,280),Size=new Size(575,30)};
   var progress=new ProgressBar{Location=new Point(32,325),Size=new Size(575,8),Visible=false,Style=ProgressBarStyle.Marquee};
   form.Controls.AddRange(new Control[]{chrome,progress});
   var install=SetupButton(form,"Install / Update",438,374,170);
   var cancel=SetupButton(form,"Cancel",308,374,115);
   bool busy=false,finished=false;
   cancel.Click+=delegate{form.Close();};
   form.FormClosing+=delegate(object sender,FormClosingEventArgs e){if(busy)e.Cancel=true;};
   install.Click+=delegate{
    if(finished){Process.Start(Bin);form.Close();return;}
    busy=true;install.Enabled=false;cancel.Enabled=false;chrome.Enabled=false;progress.Visible=true;
    var worker=new System.ComponentModel.BackgroundWorker();
    worker.DoWork+=delegate{Install(true);};
    worker.RunWorkerCompleted+=delegate(object sender,System.ComponentModel.RunWorkerCompletedEventArgs e){
     busy=false;progress.Visible=false;install.Enabled=true;cancel.Enabled=true;
     if(e.Error!=null){Tell(e.Error.Message);chrome.Enabled=true;return;}
     finished=true;install.Text="Launch Omni";cancel.Text="Close";
     foreach(Control control in form.Controls)
      if(control is Label && control.Location.Y==65)control.Text="You're ready to explore";
     if(chrome.Checked)Process.Start(Path.Combine(Folder,"OmniTools.exe"),"chrome-setup");
    };
    worker.RunWorkerAsync();
   };
   form.ShowDialog();
  }
 }
#else
 [DllImport("user32.dll")] static extern bool ShowWindowAsync(IntPtr hwnd,int n);
 [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr hwnd);
 [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
 static void ChromeSetup(){
  var extension=Path.Combine(Folder,"chrome-extension");
  if(!File.Exists(Path.Combine(extension,"manifest.json")))throw new Exception("Reinstall Omni Explorer to restore the bundled Chrome extension.");
  using(var form=SetupForm("Connect Chrome to Omni",
   "1. Open Chrome Extensions and enable Developer mode.\n2. Click Load unpacked.\n3. Paste the folder path below into the folder picker and select it.")){
   PathField(form,extension,230);
   var copied=new Label{Text="Chrome asks you to confirm this once per profile.",Location=new Point(32,275),Size=new Size(575,38)};
   form.Controls.Add(copied);
   var copy=SetupButton(form,"Copy path",32,335,125);
   copy.Click+=delegate{try{Clipboard.SetText(extension);copied.Text="Path copied. Paste it into Chrome's folder picker.";}catch(Exception e){copied.Text=e.Message;}};
   var open=SetupButton(form,"Open Chrome",169,335,145);
   open.Click+=delegate{
    var chrome=Array.Find(new[]{
     Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles),@"Google\Chrome\Application\chrome.exe"),
     Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFilesX86),@"Google\Chrome\Application\chrome.exe"),
     Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),@"Google\Chrome\Application\chrome.exe")
    },File.Exists);
    if(chrome!=null)Process.Start(chrome,"chrome://extensions/");
    else copied.Text="Open chrome://extensions/ in Google Chrome.";
   };
   var folder=SetupButton(form,"Open folder",326,335,130);
   folder.Click+=delegate{Process.Start("explorer.exe","\""+extension+"\"");};
   var done=SetupButton(form,"Done",478,384,130);
   done.Click+=delegate{form.Close();};
   form.ShowDialog();
  }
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
  Application.EnableVisualStyles();
  Application.SetCompatibleTextRenderingDefault(false);
  try{
#if SETUP
   Installer();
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
