# Arquitetura de Injeção no Desktop (Windows)

Este documento descreve os desafios e a solução definitiva adotada para injetar corretamente um renderizador WGPU (ou qualquer outra janela gráfica) como um papel de parede animado atrás dos ícones na área de trabalho do Windows (10/11), sem perder a interatividade dos ícones.

## O Problema do Windows 11
Tradicionalmente, clona-se o papel de parede enviando uma mensagem `0x052C` para o `Progman` (Gerenciador de Programas do Windows). Isso força o Explorer a separar o contêiner dos ícones (`SHELLDLL_DefView`) em uma nova janela `WorkerW`, deixando um `WorkerW` vazio para trás, onde podemos desenhar livremente.

No entanto, no Windows 11 (e dependendo de configurações como temas de Alto Contraste ou "Cor Sólida" como papel de parede), o Windows ignora solenemente a mensagem `0x052C`. O resultado:
1. O `WorkerW` vazio nunca é criado.
2. Os ícones (`SHELLDLL_DefView`) permanecem atrelados diretamente ao `Progman`.

Se o nosso código não for perfeitamente resiliente, a nossa janela gráfica pode acabar aparecendo flutuante (como um retângulo branco), bloquear os cliques nos ícones, ou simplesmente sumir.

## A Solução Definitiva (Z-Order Dinâmico)

Para garantir que a janela fique 100% atrás dos ícones e os cliques passem por ela, o algoritmo de injeção precisa funcionar dinamicamente nos dois cenários (seja com a existência do `WorkerW` ou com os ícones ainda presos no `Progman`).

### Passo a Passo da Lógica (`src/embedder.rs`)

1. **Ativação da Separação (Mensagem `0x052C`)**
   Enviamos três mensagens `SendMessageTimeoutW` seguidas para o `Progman` usando o código `0x052C`. Em seguida, aplicamos um `std::thread::sleep(Duration::from_millis(500))` para dar tempo ao Explorer de criar a árvore de janelas assincronamente.

2. **Rastreamento (`EnumWindows`)**
   Nós varremos as janelas do Windows de cima para baixo (Z-Order natural) para achar:
   - **`defview_parent`**: A janela "pai" que contém o `SHELLDLL_DefView`.
   - **`defview_hwnd`**: O Handle (ID) exato da própria sub-janela `SHELLDLL_DefView` (os ícones).
   - **`wallpaper_worker`**: A PRIMEIRA janela com nome `WorkerW` que for encontrada **logo após** achar o `defview_parent`. Se o comando `0x052C` funcionou, essa é a janela isolada e vazia destinada ao nosso papel de parede.

3. **Fallback Resiliente (Escolha do Pai)**
   - Se o `wallpaper_worker` existir: A injeção deu certo. Ele será o nosso "Pai final".
   - **Se NÃO existir** (Windows ignorou o `0x052C`): Nós não podemos tentar injetar aleatoriamente em outros `WorkerW`s. Em vez disso, nosso plano B definitivo é atrelar a janela diretamente ao **`Progman`**, que será o "Pai final".

4. **Injeção Precisa via Z-Order (`SetWindowPos`)**
   Depois de criarmos a nossa janela como Popup (`CreateWindowExW`) e atrelarmos ao Pai (`SetParent`), nós a transformamos em uma `WS_CHILD`. Mas a posição no Z-Order é o grande segredo:
   - **Se atrelamos no `WorkerW` vazio:** Como a janela é vazia e fica naturalmente atrás dos ícones, podemos inserir nossa tela gráfica no topo dela usando `HWND_TOP`.
   - **Se caímos no Fallback do `Progman`:** O `Progman` contém a janela dos ícones como sua filha. Se usarmos `HWND_TOP`, cobriremos os ícones! Se usarmos `HWND_BOTTOM`, o fundo do `Progman` pode nos esconder. A solução mágica é usar o parâmetro `hwndInsertAfter` apontando DIRETAMENTE para o ID dos ícones (`defview_hwnd`). Isso insere nossa janela **exatamente abaixo dos ícones**, independente de qualquer outra camada!

## Prevenção de "Tela Branca" no WGPU

Se inicializarmos o `eframe` (Dashboard de Interface Gráfica) e o renderizador `wgpu` de fundo no mesmo milissegundo em threads separadas, o DirectX12/Vulkan colapsa a criação de um dos *Swapchains*, gerando uma janela fantasma ("Sem Título", apenas um retângulo branco).
Para evitar a "condição de corrida", adicionamos um `std::thread::sleep(Duration::from_secs(1))` na thread de fundo, permitindo que a Interface principal ganhe exclusividade no hardware primeiro, e o Wallpaper se acople depois.
