# The console of the Windows version

The console that comes with Windows drops the images that Claude Code sends to the terminal. The one from [Windows Terminal](https://github.com/microsoft/terminal) lets them through, so Boughs installs these two files next to `Boughs.exe`, where `portable-pty` looks first. Without them, Boughs uses the console of Windows and does not ask for images.

They come unchanged from the NuGet package [Microsoft.Windows.Console.ConPTY](https://www.nuget.org/packages/Microsoft.Windows.Console.ConPTY) 1.25.261218001, signed by Microsoft and under the MIT license, in `LICENSE`. They are only for x64.

| File | Path in the package | SHA-256 |
| --- | --- | --- |
| `conpty.dll` | `runtimes/win-x64/native/` | `0942fb3251d93a0da10fdb14a67addd841ed884fa2e3198edebcf11a226d6a12` |
| `OpenConsole.exe` | `build/native/runtimes/x64/` | `df8593637a0609b291633c5652bdf887b3d7375c2e68194f56a6593525744980` |

The SHA-256 of the package is `86e2d70f26646b6d717471d31d3c66651de9c2d96fd3e893a798e1682c9054ed`.

## Updating

1. Download the new package from NuGet. It is a zip file.
2. Replace both files. They must come from the same version.
3. Check that Windows shows a valid signature from Microsoft in their properties.
4. Change the version and the hashes above.
5. Run `cargo test --test windows_terminal` on Windows. It checks that an image arrives whole.
