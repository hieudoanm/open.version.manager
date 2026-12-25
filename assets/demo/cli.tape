Output ovm-cli.gif

Set Shell "bash"
Set FontSize 18
Set Width 1280
Set Height 720
Set TypingSpeed 30ms
Set PlaybackSpeed 1.0

Hide
Type "export OVM_HOME=/tmp/ovm-demo/home"
Enter
Type "export PATH=/tmp/ovm-demo/bin:/tmp/ovm-demo/home/shims:$PATH"
Enter
Type "cd /tmp/ovm-demo/proj"
Enter
Type "clear"
Enter
Sleep 500ms
Show

Type "ovm list"
Enter
Sleep 2500ms

Type "ovm install node@22"
Enter
Sleep 12s

Type "ovm use node 22"
Enter
Sleep 1500ms

Type "node --version"
Enter
Sleep 1500ms

Type "ovm doctor"
Enter
Sleep 3s

Sleep 1s
