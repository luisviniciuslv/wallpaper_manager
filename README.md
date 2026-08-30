# Wallpaper Manager 🎨

O Wallpaper Manager é um aplicativo nativo para Windows projetado para injetar **vídeos, GIFs, imagens estáticas e Shaders procedurais** diretamente no fundo da sua Área de Trabalho, por trás dos ícones!

Construído em Rust com foco extremo em leveza e baixo consumo de recursos, ele utiliza as APIs nativas do Windows (Media Foundation) e WGPU para garantir o consumo de memória e CPU mínimos.

---

## 🚀 Como Iniciar (O Daemon)

Para que qualquer papel de parede apareça e continue atualizando, um processo invisível no fundo precisa estar rodando (o **Daemon**).

Para iniciar o Daemon, basta rodar o executável **sem nenhum argumento**. Ele identificará a janela do Windows e aguardará comandos:

```bash
cargo run
```

---

## 🛠️ Comandos (CLI)

Enquanto o Daemon estiver rodando em uma janela do terminal (ou em segundo plano), abra **outra aba do seu terminal** para controlar o seu papel de parede em tempo real usando a CLI (Command Line Interface).

### 1. Injetar uma Imagem, GIF ou Vídeo
Seta o papel de parede apontando para o arquivo desejado. (Formatos suportados: PNG, JPG, GIF, MP4, MKV, AVI, WEBM).
```bash
cargo run -- set "C:\caminho\para\sua_imagem_ou_video.mp4"
```
_Nota: Atualmente, se você não passar nenhum ID de monitor, ele renderizará o WGPU no monitor principal._

### 2. Alterar a Velocidade da Animação
Aumenta ou diminui a velocidade de reprodução de vídeos e GIFs. Valores menores deixam mais lento (ex: `0.5` é metade da velocidade), maiores deixam mais rápido (ex: `2.0` é o dobro da velocidade).
```bash
cargo run -- set-speed 1.5
```

### 3. Limpar a Tela (Remover Mídia)
Remove o vídeo ou imagem da tela, restaurando ou deixando um fundo vazio (ainda pendente de reversão total da injeção nativa).
```bash
cargo run -- clear
```

### 4. Setup (Iniciar com o Windows)
Adiciona o aplicativo no registro (HKEY_CURRENT_USER) para que o Daemon inicie silenciosamente sempre que você ligar o computador e já carregue o seu último papel de parede.
```bash
cargo run -- setup enable
# Para desativar: cargo run -- setup disable
```

### 5. Configurar Economia Extrema de Memória (RAM)
Define o quão agressivo é o modo de economia quando a área de trabalho não está visível (ex: atrás do navegador).
Se `true`, ele **destrói o vídeo da memória**, caindo o uso da RAM para ~10MB (pode demorar alguns milissegundos para recarregar quando você minimizar as telas). Se `false` (padrão), ele apenas trava a CPU/GPU em 0%, mas mantém o vídeo de 300MB engatilhado para volta instantânea.
```bash
cargo run -- config unload-ram true
```

### 6. Abrir Gerador Interativo de Shaders (Ainda não implementado)
Futuramente, abrirá a interface visual onde você poderá construir, editar e compilar shaders personalizados do tipo `WGSL` e ver a pré-visualização ao vivo na sua Área de Trabalho!
```bash
cargo run -- shader
```

### 7. Listar Monitores
Lista todos os monitores conectados e seus respectivos IDs para injeções em telas específicas (Comando base pronto, lógica de WGPU por tela em andamento).
```bash
cargo run -- list-monitors
```

---

## 🏗️ Como Compilar o Projeto do Zero

Se você estiver construindo ou desenvolvendo, você vai precisar do Rust instalado no seu computador.

1. Baixe o repositório e navegue até a pasta:
```bash
cd wallpaper_manager
```

2. Compile usando o Cargo:
```bash
cargo build --release
```

3. O executável será gerado em `target/release/wallpaper_manager.exe`.

## ⚙️ Tecnologias Utilizadas
- **Rust:** Linguagem principal focada em performance.
- **WGPU:** API Gráfica segura para renderização 2D.
- **Windows-RS / Media Foundation:** Comunicação nativa e pesada com o Windows sem necessidade de bibliotecas de terceiros como FFmpeg.
- **Clap:** Para roteamento flexível de comandos via CLI.
- **Tokio:** Para gerenciamento do IPC socket sem bloquear a Engine.
