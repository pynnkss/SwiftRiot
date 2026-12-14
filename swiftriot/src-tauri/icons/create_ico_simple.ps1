Add-Type -AssemblyName System.Drawing

$i32 = [System.Drawing.Image]::FromFile('32x32.png')

$ms = New-Object System.IO.MemoryStream
$bw = New-Object System.IO.BinaryWriter($ms)

# ICO header
$bw.Write([Int16]0)   # Reserved
$bw.Write([Int16]1)   # Type (1 = ICO)
$bw.Write([Int16]1)   # Count

$offset = 6 + 16 * 1

$bmp = New-Object System.Drawing.Bitmap($i32)
$ms2 = New-Object System.IO.MemoryStream
$bmp.Save($ms2, [System.Drawing.Imaging.ImageFormat]::Png)
$arr = $ms2.ToArray()

$bw.Write([Byte]$bmp.Width)
$bw.Write([Byte]$bmp.Height)
$bw.Write([Byte]0)
$bw.Write([Byte]0)
$bw.Write([Int16]1)
$bw.Write([Int16]32)
$bw.Write([Int32]$arr.Length)
$bw.Write([Int32]$offset)

$bw.Write($arr)

[IO.File]::WriteAllBytes('icon.ico', $ms.ToArray())
Write-Host "Created simple icon.ico"