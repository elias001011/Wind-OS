# umu-launcher 1.4.4

Cópia de <https://github.com/Open-Wine-Components/umu-launcher> (commit cf3d1b1), GPL-3.0, sem os testes. É quem prepara o
Proton para rodar fora da Steam. Dois trechos nossos, marcados com "Wind OS" no código:

- `umu_runtime.py`: com `UMU_RUNTIME_UPDATE=0` e tudo instalado, não consulta a internet a cada programa aberto.
- `umu_run.py`: o Proton e o Runtime não são mais abertos para escrita dentro da caixa do programa.
