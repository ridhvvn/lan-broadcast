#Requires -RunAsAdministrator
$ErrorActionPreference='Stop'
$inf=Join-Path $PSScriptRoot 'tools\vdd\MttVDD.inf'
$cat=Join-Path $PSScriptRoot 'tools\vdd\MttVDD.cat'
if ((Get-AuthenticodeSignature $cat).Status -ne 'Valid') { throw 'Driver catalog signature check failed.' }
if (Get-PnpDevice -PresentOnly -Class Display | Where-Object FriendlyName -eq 'Virtual Display Driver') {
    Write-Host 'Virtual Display Driver is already installed.'
} else {
    # Create the root device required by this INF, then let Windows verify and bind the signed package.
    Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Runtime.InteropServices;
using System.ComponentModel;
public static class DisplaySetup {
 [StructLayout(LayoutKind.Sequential)] struct Device {public int size;public Guid cls;public uint dev;public IntPtr reserved;}
 [DllImport("setupapi.dll",SetLastError=true)] static extern IntPtr SetupDiCreateDeviceInfoList(ref Guid cls,IntPtr parent);
 [DllImport("setupapi.dll",SetLastError=true,CharSet=CharSet.Unicode)] static extern bool SetupDiCreateDeviceInfoW(IntPtr set,string name,ref Guid cls,string desc,IntPtr owner,int flags,ref Device dev);
 [DllImport("setupapi.dll",SetLastError=true,CharSet=CharSet.Unicode)] static extern bool SetupDiSetDeviceRegistryPropertyW(IntPtr set,ref Device dev,int prop,byte[] buf,int length);
 [DllImport("setupapi.dll",SetLastError=true)] static extern bool SetupDiCallClassInstaller(int fn,IntPtr set,ref Device dev);
 [DllImport("setupapi.dll")] static extern bool SetupDiDestroyDeviceInfoList(IntPtr set);
 [DllImport("newdev.dll",SetLastError=true,CharSet=CharSet.Unicode)] static extern bool UpdateDriverForPlugAndPlayDevicesW(IntPtr owner,string id,string inf,int flags,out bool reboot);
 static void Check(bool ok){if(!ok) throw new Win32Exception(Marshal.GetLastWin32Error());}
 public static bool Install(string inf){
  Guid cls=new Guid("4D36E968-E325-11CE-BFC1-08002BE10318");
  IntPtr set=SetupDiCreateDeviceInfoList(ref cls,IntPtr.Zero);
  Check(set!=new IntPtr(-1));
  Device d=new Device();d.size=Marshal.SizeOf(d);
  try{
   Check(SetupDiCreateDeviceInfoW(set,"Display",ref cls,null,IntPtr.Zero,1,ref d));
   string id=@"Root\MttVDD";
   byte[] data=Encoding.Unicode.GetBytes(id+"\0\0");
   Check(SetupDiSetDeviceRegistryPropertyW(set,ref d,1,data,data.Length));
   Check(SetupDiCallClassInstaller(0x19,set,ref d));
   bool restart;
   try {Check(UpdateDriverForPlugAndPlayDevicesW(IntPtr.Zero,id,inf,0,out restart));}
   catch {SetupDiCallClassInstaller(5,set,ref d);throw;}
   return restart;
  } finally {SetupDiDestroyDeviceInfoList(set);}
 }
}
'@
    if ([DisplaySetup]::Install($inf)) {Write-Host 'Restart Windows before launching.'}
}
$program=Join-Path $PSScriptRoot 'tools\mtx\mediamtx.exe'
foreach ($rule in @(@('TCP',8080),@('UDP',8189))) {
    $name="LAN Broadcast $($rule[0]) $($rule[1])"
    if (!(Get-NetFirewallRule -DisplayName $name -ErrorAction SilentlyContinue)) {
        New-NetFirewallRule -DisplayName $name -Direction Inbound -Action Allow -Profile Private -Program $program -Protocol $rule[0] -LocalPort $rule[1] -RemoteAddress LocalSubnet | Out-Null
    }
}
Write-Host 'Setup complete. Run lan-broadcast.exe as your regular user.'
