# Send Ctrl+Alt+C as real keyboard input, so a global hotkey registered by another process fires.
#   powershell -File bench\send-hotkey.ps1
$ErrorActionPreference = "Stop"
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Keys {
    [StructLayout(LayoutKind.Explicit, Size = 32)]
    struct KEYBDINPUT { [FieldOffset(0)] public ushort wVk; [FieldOffset(2)] public ushort wScan;
                        [FieldOffset(4)] public uint dwFlags; [FieldOffset(8)] public uint time;
                        [FieldOffset(16)] public IntPtr dwExtraInfo; }
    [StructLayout(LayoutKind.Explicit, Size = 40)]
    struct INPUT { [FieldOffset(0)] public uint type; [FieldOffset(8)] public KEYBDINPUT ki; }
    [DllImport("user32.dll", SetLastError = true)]
    static extern uint SendInput(uint count, INPUT[] inputs, int size);
    static INPUT Key(ushort vk, bool up) {
        var input = new INPUT { type = 1 };
        input.ki.wVk = vk;
        input.ki.dwFlags = up ? 0x0002u : 0u;
        return input;
    }
    public static void CtrlAltC() {
        var inputs = new[] { Key(0x11, false), Key(0x12, false), Key(0x43, false), Key(0x43, true), Key(0x12, true), Key(0x11, true) };
        int size = Marshal.SizeOf(typeof(INPUT));
        if (size != 40) throw new InvalidOperationException("INPUT is " + size + " bytes, expected 40");
        uint sent = SendInput((uint)inputs.Length, inputs, size);
        if (sent != inputs.Length) throw new InvalidOperationException("SendInput sent " + sent + " of " + inputs.Length + ", error " + Marshal.GetLastWin32Error());
    }
}
"@
[Keys]::CtrlAltC()
Write-Host "sent Ctrl+Alt+C"
