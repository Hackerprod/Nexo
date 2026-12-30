mkdir -p /tmp/m; cd /tmp/m; N=$OLDPWD/hecho/nexo; V=$OLDPWD/contrato/valido
cat > a.n <<'F'
fn Main() {
    Print("hola {8 + 9}");
}
F
mirar() {
  $N build --debug $2 $1 -o x 2>&1 | head -5
  codesign -v x 2>&1 | head -3
  perl -e "alarm 20; exec @ARGV" ./x > out 2>&1 < /dev/null; r=$?
  if [ $r != 0 ] && [ -n "$3" ]; then
    echo "== $1: $r"; head -c 600 out; file x; otool -l x | head -90; dyld_info -validate_only x 2>&1 | head
    lldb --batch -o run -o bt -o "register read" -o "disassemble -p -c 12" ./x 2>&1 | head -80
  fi
  echo "$r $(basename $1)"
}
mirar a.n --no-hot si; cat out
mirar a.n "" si; cat out
