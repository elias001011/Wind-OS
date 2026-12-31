# Verifica a pasta antes de desmontar ou apagar qualquer coisa. Devolve o caminho absoluto.
validar_pasta_iso() {
    if [ -L "$1" ]; then echo "A pasta da ISO não pode ser um link simbólico." >&2; return 1; fi
    pasta=$(realpath -m -- "$1") || return 1
    case "$PWD/" in "$pasta/"*) echo "Escolha uma pasta de trabalho separada do código." >&2; return 1 ;; esac
    case "$pasta" in / | "" | *[[:space:]]*) echo "Escolha uma pasta de trabalho sem espaços, fora da raiz." >&2; return 1 ;; esac
    marca="$pasta/.windos-iso-workdir"
    dono=$(id -u)
    if [ -e "$pasta" ]; then
        if [ ! -d "$pasta" ] || [ "$(stat -c %u "$pasta")" != "$dono" ]; then
            echo "A pasta de trabalho existente não pertence ao montador da ISO: $pasta" >&2; return 1
        fi
        if [ -e "$marca" ] || [ -L "$marca" ]; then
            [ -f "$marca" ] && [ ! -L "$marca" ] && [ "$(stat -c %u "$marca")" = "$dono" ] &&
                [ "$(cat "$marca")" = "Wind OS ISO workdir" ] ||
                { echo "A marca da pasta de trabalho é inválida: $pasta" >&2; return 1; }
        elif [ -n "$(find "$pasta" -mindepth 1 -maxdepth 1 -print -quit)" ]; then
            echo "A pasta de trabalho não está vazia e não pertence ao montador da ISO: $pasta" >&2; return 1
        fi
    fi
    printf '%s\n' "$pasta"
}
