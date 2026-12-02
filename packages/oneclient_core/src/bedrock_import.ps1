# The file path is passed as process data, never interpolated into this script.
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

public static class BedrockFileActivation {
    [ComImport, Guid("2e941141-7f97-4756-ba1d-9decde894a3d"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IApplicationActivationManager {
        [PreserveSig] int ActivateApplication([MarshalAs(UnmanagedType.LPWStr)] string app, [MarshalAs(UnmanagedType.LPWStr)] string args, uint options, out uint pid);
        [PreserveSig] int ActivateForFile([MarshalAs(UnmanagedType.LPWStr)] string app, IntPtr items, [MarshalAs(UnmanagedType.LPWStr)] string verb, out uint pid);
        [PreserveSig] int ActivateForProtocol([MarshalAs(UnmanagedType.LPWStr)] string app, IntPtr items, out uint pid);
    }
    public static void Import(string app, string path) {
        object manager = Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("45ba127d-10a8-46ea-8ab7-56ea9078943c")));
        try {
            uint pid;
            // GDK uses full-trust application activation, not the UWP file contract.
            // Windows file names cannot contain a quote; quote the path as one argument.
            Marshal.ThrowExceptionForHR(((IApplicationActivationManager)manager).ActivateApplication(app, "\"" + path + "\"", 0, out pid));
        } finally {
            Marshal.FinalReleaseComObject(manager);
        }
    }
}
'@
# GDK ignores file arguments in an already running game. Keep the staged pack for retry.
if (Get-Process -Name Minecraft.Windows -ErrorAction SilentlyContinue) { throw 'Close Minecraft, then import this pack again.' }
# Prefer the release game; Preview is used only when release isn't installed.
$package = Get-AppxPackage -Name Microsoft.MinecraftUWP | Select-Object -First 1
if (!$package) { $package = Get-AppxPackage -Name Microsoft.MinecraftWindowsBeta | Select-Object -First 1 }
if (!$package) { throw 'Install Minecraft for Windows before importing packs.' }
$manifest = Get-AppxPackageManifest -Package $package.PackageFullName
$application = @($manifest.Package.Applications.Application)[0]
$aumid = $package.PackageFamilyName + '!' + $application.Id
[BedrockFileActivation]::Import($aumid, $env:ONCLENT_BEDROCK_IMPORT_PATH)

