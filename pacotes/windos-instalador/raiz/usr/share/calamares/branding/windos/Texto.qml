import QtQuick
import "."

Text {
    property bool forte: false
    textFormat: Text.PlainText
    color: Cores.texto
    font.family: Cores.letra
    font.pixelSize: 14
    font.hintingPreference: Font.PreferNoHinting
    // Sem a placa de vídeo, o Qt engrossa a letra clara no fundo escuro: um peso a menos dá o mesmo desenho da Wind.
    font.weight: forte ? Font.Medium : Font.Normal
    elide: Text.ElideRight
}
