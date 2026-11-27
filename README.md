# CharOS

Um sistema para jogos com a interface **inteiramente em caracteres**, em cima do **Bazzite** (desktop).

Do Bazzite vêm o kernel, os drivers, a Steam, o gamescope e as atualizações automáticas. O CharOS troca a área de trabalho por uma tela em modo texto: menu, relógio em letras grandes, biblioteca de jogos, Wi-Fi, som e efeitos de fundo animados, tudo desenhado com caracteres.

![Início](docs/inicio.png)

## Estrutura

| Caminho | O que tem |
|---|---|
| `charsh/` | A interface, em Rust + ratatui. Um binário só. |
| `image/` | Arquivos copiados para a imagem: a sessão `CharOS` e a configuração do terminal |
| `Containerfile` | Monta a imagem: compila o `charsh` e coloca tudo em cima de `ghcr.io/ublue-os/bazzite:stable` |
| `.github/workflows/build.yml` | Roda os testes, monta a imagem e publica em `ghcr.io/brunohinz/charos` |

## Como funciona

1. Na tela de login, você escolhe a sessão **CharOS**.
2. A sessão abre o `cage` (um compositor que mostra uma janela por vez, em tela cheia) com o terminal `foot`, e o `foot` roda o `charsh`.
3. Jogos e aplicativos gráficos abrem por cima. Quando fecham, a interface volta.
4. **ENERGIA > Sair do CharOS** volta para a tela de login, onde dá para escolher o Plasma (KDE) normal.

## Rodar a interface no Mac ou no Linux (para desenvolver)

```bash
cd charsh
cargo run --release -- --demo
```

Fora do Linux, o modo demo liga sozinho, com jogos, redes e volume de exemplo. No Terminal do macOS as cores ficam aproximadas (ele não tem cor de 24 bits). O iTerm2, o Ghostty ou o kitty mostram as cores certas.

Para gerar uma imagem de cada tela sem abrir o terminal:

```bash
./target/release/charsh --snapshot jogos 150x42 jogos.html
```

## Controles

| Teclado | Controle | Ação |
|---|---|---|
| setas, `hjkl`, Tab | direcional, analógico | navegar |
| Enter, espaço | A, Start | abrir / confirmar |
| Esc | B, Select | voltar |
| PgUp / PgDn | LB / RB | pular página |
| `1` a `9` | | ir direto para uma seção do menu |
| Ctrl+Q | | sair do CharOS |

Se a Steam estiver aberta em segundo plano, o Steam Input pode assumir o controle. Na configuração "Desktop" da Steam, o direcional já vira setas e o A vira Enter, então continua funcionando.

## Seções

- **Início**: relógio grande, data, rede, som e bateria
- **Jogos**: lê a biblioteca da Steam (inclusive outras pastas de biblioteca) e abre o jogo direto. Também tem a Steam em modo TV.
- **Aplicativos**: todos os apps instalados (sistema e Flatpak), com busca digitando
- **Terminal**: abre um shell de verdade no mesmo terminal. `exit` volta.
- **Rede**: Wi-Fi pelo NetworkManager, com senha
- **Som**: volume e mudo (PipeWire / `wpctl`)
- **Visual**: 6 efeitos de fundo (chuva de caracteres, plasma, fogo, hiperespaço, donut 3D, nenhum), 5 temas de cor e o brilho do fundo
- **Sistema**: informações da máquina, atualização (`ujust update`) e monitor de recursos
- **Energia**: desligar, reiniciar, suspender e sair

As preferências ficam em `~/.config/charos/config`.

## Publicar a imagem

1. Crie um repositório no GitHub (por exemplo `charos`) e envie este projeto.
2. O GitHub Actions monta e publica `ghcr.io/brunohinz/charos:latest`. A primeira vez leva uns 15 a 25 minutos.
3. Em **Packages** no GitHub, deixe o pacote `charos` como **público**. Assim o PC baixa sem precisar de login.

## ISO do CharOS

Toda vez que um push publica uma imagem nova, o workflow **iso** monta a ISO instaladora com o `bootc-image-builder`. Ela fica em **Actions > iso > (última execução) > Artifacts > charos-iso**, por 7 dias. Para montar de novo a qualquer hora, use **Run workflow**.

1. Baixe o `charos-iso` (vem em .zip), extraia e copie o `charos.iso` para o pendrive do Ventoy.
2. Dê boot pelo pendrive. O instalador (Anaconda) pede o disco, o usuário e a senha.
3. Depois de instalar, o sistema já acompanha `ghcr.io/brunohinz/charos:latest` e se atualiza sozinho.

A instalação **apaga o disco escolhido**. Não é uma ISO "live": ela só instala.

Para montar a ISO numa máquina Linux com podman: `./iso/build-iso.sh`.

## Instalar no PC sem a ISO própria

1. Instale o Bazzite (desktop, KDE) normalmente, pela ISO oficial (o Ventoy serve).
2. No terminal do Bazzite:

   ```bash
   sudo bootc switch ghcr.io/brunohinz/charos:latest
   ```

3. Reinicie. Na tela de login, escolha a sessão **CharOS**. O login lembra a última sessão escolhida.

Para voltar ao Bazzite puro: `sudo bootc switch ghcr.io/ublue-os/bazzite:stable`. Como o sistema é atômico, também dá para escolher a versão anterior no menu do boot.

## Próximos passos

- ISO "live", que roda direto do pendrive antes de instalar (Titanoboa do Universal Blue)
- Entrar direto na sessão CharOS, sem passar pela tela de login
- Mais seções: Bluetooth, monitores, loja Flathub em texto
