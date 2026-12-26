#!/bin/bash
# Baixar, atualizar e dividir o Proton, com um GitHub e uma Valve de mentira neste computador. Não usa a internet.
#   testes/proton.sh CAMINHO/windos-windows
set -e
app=$(realpath "$1")
t=$(mktemp -d); trap 'kill $servidor 2>/dev/null || true; rm -rf "$t"' EXIT
export HOME=$t/casa XDG_DATA_HOME=$t/casa/.local/share XDG_CONFIG_HOME=$t/casa/.config no_proxy=127.0.0.1 LANG=pt_BR.UTF-8
mkdir -p "$HOME" "$t/site"
falhou() { echo "FALHOU: $*"; exit 1; }
certo() { echo "certo: $*"; }

# Um Proton de mentira: versão, com 3 MB para o download não caber num instante.
proton() {
    local n=proton-cachyos-$1-slr-x86_64 d=$t/m/proton-cachyos-$1-slr-x86_64
    mkdir -p "$d" "$t/site/dl"
    echo "1 cachyos-$1-slr" > "$d/version"
    printf '"manifest"\n{\n  "require_tool_appid" "4183110"\n}\n' > "$d/toolmanifest.vdf"
    echo '#!/bin/sh' > "$d/proton"; chmod +x "$d/proton"
    head -c 3000000 /dev/urandom > "$d/peso"
    tar -C "$t/m" -cJf "$t/site/dl/$n.tar.xz" "$n"
}
lista() {
    mkdir -p "$t/site/repos/CachyOS/proton-cachyos"
    python3 - "$t/site" "$@" > "$t/site/repos/CachyOS/proton-cachyos/releases" <<'P'
import hashlib, json, os, sys
site, out = sys.argv[1], []
for v in sys.argv[2:]:
    n = f"proton-cachyos-{v}-slr-x86_64.tar.xz"; d = open(f"{site}/dl/{n}", "rb").read()
    out.append({"tag_name": f"cachyos-{v}-slr", "assets": [{"name": n, "size": len(d), "browser_download_url": f"http://127.0.0.1:{os.environ['PORTA']}/dl/{n}", "digest": "sha256:" + hashlib.sha256(d).hexdigest()}]})
print(json.dumps(out))
P
}
valve() {
    local d=$t/site/steamrt4/images/$1; mkdir -p "$d" "$t/v/SteamLinuxRuntime_4"
    printf '#Name\tVersion\nsteamrt4\t%s\t\t\n' "$1" > "$t/v/SteamLinuxRuntime_4/VERSIONS.txt"
    tar -C "$t/v" -cJf "$d/SteamLinuxRuntime_4.tar.xz" SteamLinuxRuntime_4
    (cd "$d" && sha256sum SteamLinuxRuntime_4.tar.xz | sed 's/  / */' > SHA256SUMS)
    echo "$1" > "$t/site/steamrt4/images/latest-public-beta.txt"
}

export PORTA=$((20000 + RANDOM % 20000))
# O servidor sabe continuar um download, como o do GitHub.
python3 - "$t/site" "$t/pedidos" <<'P' &
import http.server, os, sys
site, log = sys.argv[1:]
class H(http.server.BaseHTTPRequestHandler):
    def do_HEAD(self): self.do_GET()
    def do_GET(self):
        with open(log, "a") as f: f.write(f"{self.command} {self.path} {self.headers.get('Range', '')}\n")
        try: d = open(site + self.path.split("?")[0], "rb").read()
        except OSError: self.send_error(404); return
        r = self.headers.get("Range"); a = int(r[6:].split("-")[0]) if r else 0
        self.send_response(206 if r else 200)
        if r: self.send_header("Content-Range", f"bytes {a}-{len(d)-1}/{len(d)}")
        self.send_header("Content-Length", str(len(d) - a)); self.end_headers()
        if self.command == "GET": self.wfile.write(d[a:])
    def log_message(self, *a): pass
http.server.ThreadingHTTPServer(("127.0.0.1", int(os.environ["PORTA"])), H).serve_forever()
P
servidor=$!
export WINDOS_GITHUB=http://127.0.0.1:$PORTA WINDOS_VALVE=http://127.0.0.1:$PORTA
for i in $(seq 50); do curl -s -o /dev/null "$WINDOS_GITHUB/" && break; sleep .1; done
S=$HOME/.local/share/Steam/compatibilitytools.d; P=proton-cachyos-11.0-20260101-slr-x86_64; N=proton-cachyos-11.0-20260202-slr-x86_64

proton 11.0-20260101; lista 11.0-20260101; valve 4.0.1
"$app" baixar cachyos > "$t/saida" || falhou "não baixou: $(cat "$t/saida")"
[ -f "$S/$P/proton" ] && [ -f "$HOME/.local/share/umu/steamrt4/.installed.ok" ] || falhou "não ficou na pasta de todos"
[ "$(readlink "$HOME/.steam/steam")" = "$HOME/.local/share/Steam" ] || falhou "atalho da Steam"
certo "baixa, confere e guarda onde a Steam, o Lutris e o umu procuram"

H=$HOME/.var/app/com.heroicgameslauncher.hgl/config/heroic
grep -q "$H/tools/proton/Wind-OS-Proton/proton" "$H/config.json" && [ -f "$H/tools/proton/Wind-OS-Proton/proton" ] || falhou "o Heroic não foi preparado"
certo "o Heroic já nasce com o Proton daqui"

: > "$t/pedidos"; "$app" baixar cachyos > /dev/null; ! grep -q "GET /dl" "$t/pedidos" || falhou "baixou de novo o que já tinha"
certo "não baixa duas vezes"

[ "$("$app" atualizacoes)" = "[]" ] || falhou "inventou uma atualização"
proton 11.0-20260202; lista 11.0-20260202 11.0-20260101; valve 4.0.2
"$app" atualizacoes --procurar | grep -q '"para":"11.0-20260202"' || falhou "não achou a versão nova"
# Metade do arquivo já veio antes de a internet cair.
mkdir -p "$HOME/.local/share/windos-windows/baixados"
head -c 1000000 "$t/site/dl/$N.tar.xz" > "$HOME/.local/share/windos-windows/baixados/cachyos-11.0-20260202.parte"
: > "$t/pedidos"; "$app" atualizar > "$t/saida" || falhou "não atualizou: $(cat "$t/saida")"
grep -q "GET /dl/$N.tar.xz bytes=1000000-" "$t/pedidos" || falhou "não continuou de onde parou: $(cat "$t/pedidos")"
[ -d "$S/$N" ] && [ ! -d "$S/$P" ] || falhou "a versão antiga ficou: $(ls "$S")"
grep -q 4.0.2 "$HOME/.local/share/umu/steamrt4/VERSIONS.txt" || falhou "as bibliotecas da Valve não atualizaram"
[ "$(basename "$(readlink "$H/tools/proton/Wind-OS-Proton")")" = "$N" ] || falhou "o Heroic ficou na antiga"
certo "atualiza, continua de onde parou, apaga a antiga e leva o Heroic junto"

mkdir -p "$H/GamesConfig"; echo "{\"wineVersion\":{\"bin\":\"$HOME/.steam/steam/compatibilitytools.d/$N/proton\"}}" > "$H/GamesConfig/jogo.json"
proton 11.0-20260303; lista 11.0-20260303 11.0-20260202; "$app" atualizacoes --procurar > /dev/null; "$app" atualizar > /dev/null
[ -d "$S/$N" ] || falhou "apagou uma versão que um jogo do Heroic usa"
certo "não apaga a versão que outro programa usa"

echo '{"version":"v0","defaultSettings":{"wineVersion":{"bin":"/bin/sh","name":"meu","type":"proton"}}}' > "$H/config.json"
"$app" preparar heroic; grep -q '"meu"' "$H/config.json" || falhou "trocou a escolha da pessoa no Heroic"
certo "respeita o Proton que a pessoa escolheu no Heroic"

proton 11.0-20260404; lista 11.0-20260404; echo estragado >> "$t/site/dl/proton-cachyos-11.0-20260404-slr-x86_64.tar.xz"
sed -i 's/"size": [0-9]*/"size": 0/' "$t/site/repos/CachyOS/proton-cachyos/releases"
"$app" atualizacoes --procurar > /dev/null; ! "$app" atualizar > "$t/saida" 2>&1 || falhou "aceitou um arquivo com defeito"
grep -q "defeito" "$t/saida" && [ ! -d "$S/proton-cachyos-11.0-20260404-slr-x86_64" ] || falhou "arquivo com defeito: $(cat "$t/saida")"
certo "recusa um arquivo com defeito"

kill $servidor; ! "$app" atualizacoes --procurar 2> "$t/saida" || falhou "sem internet"
grep -q "Sem internet" "$t/saida" || falhou "aviso sem internet: $(cat "$t/saida")"
certo "sem internet, diz o motivo"
