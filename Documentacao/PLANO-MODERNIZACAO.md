# Kuba Audio — plano de modernização

Revisão de 13/12/2026. Referência do código: `4db63bd`, Android 1.2.10 e Windows 0.2.8. Android beta 5 e Windows beta 4 testados localmente. Validação física pendente. Os números dos PRs indicam ordem de trabalho.

O objetivo é permitir que a comunidade traduza o aplicativo, reduzir divergências entre telas e facilitar a manutenção. A migração para Kotlin e a escolha da interface do Windows têm decisões independentes.

## Fotos do Mali 2 — 13/12/2026

Android 1.3.0-beta.5 (135), Windows 0.2.9-beta.4 e site local. Os GIFs foram retirados. Fotos originais com enquadramento quadrado central indicam o estado disponível em cada plataforma. O site usa cinco fotos, o Android quatro e o Windows três. Desconectar retorna diretamente ao estojo fechado. Sem mudança nos comandos do fone.

Passaram 13 testes Kotlin, 18 Rust, 8 Node, 4 verificações visuais do Windows e o roteiro de navegador em dois idiomas. Lint sem avisos. Pendente validar a conexão física. Sem publicação.

## Android 1.3.0-beta.4 (134) — 13/12/2026

- O seletor por aplicativo usa a API 33. Android 8 a 12 seguem o idioma do sistema. A anotação tools:targetApi documenta essa diferença no manifesto.
- A WebView continua com JavaScript para os controles. A exceção de lint fica restrita ao método de ativação. A política da página bloqueia scripts embutidos e o cliente filtra os caminhos dos recursos. O aplicativo mantém o bloqueio de rede e de arquivos externos.
- Backup desativado. Regras explícitas excluem os dados do backup antigo, da nuvem e da transferência direta. Conferidos certificado, permissões e versões mínimas contra o APK beta 3.
- Lint sem erros ou avisos. Passaram 13 testes Kotlin, validação dos recursos, inspeção do APK, 8 testes Node e 18 testes Rust em cada idioma. As quatro verificações visuais passaram no Windows com egui.
- [Teste de navegador](../tests/controls-browser.cjs) em inglês e português, com Chrome e ponte simulada, nas larguras 320, 360, 390, 700 e 1100 px. Inclui rejeição de script embutido, imagens, controles e reconexão.
- Pendente em hardware. Validar atualização sobre a beta 3, idioma, leitor de tela, preferências, reconexão e bateria com o Mali 2. Medir memória e consumo com o celular. Nenhum dispositivo ADB disponível nesta rodada.

## Beta 3 — 13/12/2026

- Android 1.3.0-beta.3 (133). Migração do código nativo e dos testes para Kotlin concluída. Nenhum arquivo Java em app/src. A interface local continua em HTML e JavaScript. Pacote com.mali2.inspector e assinatura de depuração preservados.
- A conexão verifica a permissão Bluetooth e trata sua revogação. A atividade descarta respostas de uma conexão antiga após a troca de dispositivo. O lint volta a interromper a validação em caso de erro.
- Passaram os 11 testes Kotlin com respostas simuladas, incluindo identificação, sequência de comandos, ganhos, recuperação de falha e perfil já aplicado. Conferidos recursos, conteúdo do APK e certificado. Lint sem erros, com três avisos sobre localeConfig, JavaScript na WebView e regras de backup.
- Windows 0.2.9-beta.3 em Rust com egui. Compilação release aprovada. Os mesmos 18 testes passaram em português e inglês. Quatro verificações visuais cobriram as telas inicial e avançada nos dois idiomas.
- Oito testes web aprovados. Testes de interface no Chrome com ponte Android simulada cobriram os dois idiomas e larguras de 320 a 1100 px.
- Próxima etapa em hardware. Instalar sobre a versão anterior, conferir preferências, reconexão, modos e ganhos no Mali 2. Medir memória e consumo de bateria no celular. Os testes locais não comprovam o comportamento físico. Nenhuma publicação no GitHub.

## Histórico da beta 2 em 13/12/2026

- Android 1.3.0-beta.2 (132) compilado. O receptor de conexão passou para Kotlin. Erros do protocolo agora usam códigos e mensagens localizadas. A sessão Bluetooth continua em Java.
- Site e Android montam os mesmos controles de modo e ganho. O redirecionamento da demonstração respeita o idioma escolhido.
- O Windows informou que o Mali 2 estava desconectado. O ADB não encontrou celular. Nesta rodada, testar a interface com dados simulados e medir os processos disponíveis no computador.

### Resultados da beta 2

- PT-BR e EN cobrem os controles compartilhados, os diálogos, as notificações, os 21 códigos de erro ANC do Android e as mensagens do controlador usadas pelo EXE. Os identificadores de comandos e campos de diagnóstico são estáveis. Mensagens de bibliotecas externas seguem o idioma de origem. O menu de investigação independente fica fora do aplicativo.
- Windows passou nos 18 testes em cada idioma, incluindo recuperação de escrita simulada e perfil com ganho alterado. As quatro capturas de validação passaram em 1312 × 850. A consulta real de mídia retornou metadados nos dois idiomas. O leitor de curvas rejeita cabeçalho menor que quatro bytes antes de indexá-lo.
- Android passou nos testes Java de protocolo, no verificador de recursos e na inspeção do APK. O certificado SHA-256 coincide com o da versão 1.2.10. Lint com zero erros e três avisos sobre configuração de idioma, JavaScript local e backup. A tarefa de testes unitários Gradle não encontrou testes. Os testes do protocolo são executados separadamente com javac e java.
- Oito testes Node passaram. O Chrome executou a página web e os recursos da WebView local com ponte simulada, em PT-BR e EN, nas larguras de 320, 360, 390, 700 e 1100 px. Foram verificados cancelamento do aviso web, troca de modo, limites de ganho, cache, diagnóstico, mídia, restauração e limpeza de ajustes pendentes ao reconectar. A simulação confirma o envio das ações para a ponte. A persistência no telefone continua pendente.

### Avaliação Windows

Cinco execuções locais por interface, em janelas ocultas. Após dois segundos, medir três segundos de CPU. Valores medianos. A soma dos bytes privados inclui os processos do WebView2.

| Implementação | Processos | Memória privada | Tempo de CPU em 3 s | Inicialização observada |
|---|---:|---:|---:|---:|
| Rust com egui, opção `--benchmark-ui`, sem Bluetooth | 1 | 184,1 MiB | 0 ms na resolução da medição | 233 ms até WaitForInputIdle |
| Protótipo WebView2 com ponte simulada | 6 | 267,6 MiB | 125 ms | 389 ms até concluir ações simuladas |

Os marcos de inicialização e as cargas das telas diferem. Repetir com fluxos equivalentes antes de comparar latência. O protótipo usou mais 83,5 MiB nesta amostra. Manter egui na versão Windows distribuível. Os componentes compartilhados já rodam no navegador, na interface Android e no teste Windows. A transferência da interface completa ao EXE depende da paridade de controles e do custo de execução.

O ensaio [SharedControls.cs](../tests/SharedControls.cs) usa o SDK Microsoft.Web.WebView2 1.0.2903.40 para .NET Framework x64, runtime 158.0.4370.61. Compilar com as referências Core e WinForms, ao lado de WebView2Loader.dll x64. Executar na raiz do repositório após montar os assets Android. O ensaio usa apenas arquivos locais e encerra a janela após a medição.

### Validação física pendente

Com o telefone disponível, testar atualização sobre 1.2.10, idiomas por aplicativo, autorização e cancelamento, notificação em segundo plano, mídia, bateria informada pelo sistema e reconexão do mesmo fone com memória ligada e desligada. Verificar o caso de desconexão durante leitura e a troca de fone. Medir memória do processo e consumo de bateria com o mesmo intervalo, volume e estado de tela em ambas as versões. Repetir os testes de reconexão física no Windows. Validar leitor de tela e escala do sistema. Nenhuma publicação foi feita nesta rodada.

## Histórico da beta 1 em 12/12/2026

| Frente | Entregue nesta rodada | Próxima verificação |
|---|---|---|
| Android | APK 1.3.0-beta.1 (131), MediaCard em Kotlin, idiomas PT-BR e EN na WebView, diálogos e notificações | Atualizar sobre 1.2.10 no celular, testar mídia, notificações, bateria e reconexão |
| Windows | EXE experimental baseado em 0.2.8, nomes descritivos no layout e catálogo para os controles | Conferir escalas de tela, mensagens do controlador e medições de desempenho |
| Site e Android | Catálogo compartilhado com 92 chaves e ajuste dos limites por passo | Unificar os componentes de modos e ganhos, preservando cada transporte |
| Comunidade | [Guia de traduções](TRADUCOES.md) e testes de catálogos | Revisar textos técnicos ainda em português e a demonstração antiga |

### Evidências da primeira rodada

- Windows passou nos 18 testes em cada idioma. O EXE ainda usa egui. A avaliação de WebView2 está pendente.
- Node passou nos 7 testes de protocolo e interface. Chrome carregou o painel web e os recursos Android compilados em PT-BR e EN. Larguras verificadas de 320, 360, 390, 700 e 1100 px, sem rolagem horizontal. Na simulação Android, a ponte recebeu ações de conexão, modo, transparência mínima e máxima, memória e diagnóstico.
- Android passou em compilação, verificação estrutural, teste Java de ANC e conferência do conteúdo do APK. O certificado coincide com o de 1.2.10. O lint apontou zero erros e quatro avisos sobre localeConfig, ortografia de “Comando”, JavaScript na WebView e política de backup.
- O ADB não detectou celular. A validação com Mali 2 físico, o leitor de tela, o consumo de bateria e a comparação de desempenho permanecem pendentes. A simulação não comprova escrita no fone.
- Os rótulos principais estão traduzidos. Algumas mensagens técnicas de protocolo e do controlador nativo permanecem em português. Java e Kotlin coexistem. A interface única continua em estudo.

## PR 1 — Registrar o comportamento atual

Usar o [roteiro de compilação e testes](COMPILACAO.md) e salvar capturas das três interfaces com os mesmos dados. Registrar versão, plataforma, tamanho da tela, escala, idioma, resultado e origem da evidência. Distinguir simulação, teste com fone e teste pendente.

| Fluxo | Android | Windows | Site |
|---|---|---|---|
| Conexão | Bluetooth do sistema e sessão de controle | Bluetooth pelo aplicativo Rust | Seleção da porta pelo Web Serial |
| Normal, Cancelamento e Transparência | Confirmar comando | Confirmar comando | Confirmar comando |
| Ganhos ANC e transparência | Ler, aplicar, reler e restaurar ganhos | Mesmo roteiro | Mesmo roteiro |
| Lembrar ajustes | Validar por dispositivo | Validar por dispositivo | Fora do escopo atual |
| Mídia e volume | Controles do celular | Controles do computador | Fora do escopo atual |
| Bateria | Nível geral informado pelo sistema | Valor disponível no sistema | Fora do escopo atual |
| Diagnóstico | Confirmar, cancelar e exportar | Validar exportação ANC | Validar arquivo exportado |

**Critério de conclusão.** Reproduzir conexão, interrupção durante leitura, recusa de permissão, reconexão e reinício do app. Registrar as diferenças conhecidas antes de mexer na interface. No Android, testar também a atualização sobre o APK instalado, a notificação em segundo plano e as fotos de conexão e desconexão.

## PRs 2 e 3 — Português e inglês

1. Começar no Android. Extrair diálogos, notificações, erros e descrições de acessibilidade para `res/values/strings.xml` e `res/values-en/strings.xml`. Usar português brasileiro como idioma padrão.
2. Extrair os textos do HTML e JavaScript em `assets/cuba_v4/index.html`. Carregar traduções locais no idioma do aplicativo. Fazer a ponte nativa retornar códigos estáveis com parâmetros para mensagens dinâmicas.
3. Aproveitar os dicionários de `docs/controles/controls.mjs` como base do catálogo web compartilhado com a WebView. Preservar links com `?lang=en`. Conferir página inicial e demonstração.
4. No Windows, separar textos de `ui.rs` em recursos carregados pelo Rust. Reutilizar as chaves dos controles comuns. Manter identificadores do protocolo, preferências e campos de diagnóstico estáveis.
5. Documentar como contribuir com um idioma por pull request. Incluir exemplo com valor em dB, plural, erro e rótulo acessível. Validar chaves faltantes, duplicadas e parâmetros divergentes automaticamente.

**Critério de conclusão.** Percorrer os fluxos em PT-BR e EN, inclusive erros. Verificar o idioma padrão em sistema sem tradução. Trocar de idioma com ajustes salvos e conferir os valores. APK e EXE devem abrir sem internet.

## PR 4 — Melhorar a legibilidade do Windows

Renomear variáveis curtas de `src/layout.rs` conforme o significado de cada medida. Extrair espaçamentos repetidos e separar cálculos por seção. Manter o desenho em `src/ui.rs` e documentar os pontos de mudança do layout. Rever os nomes em alterações pequenas, com comparações visuais.

**Critério de conclusão.** Comparar antes e depois nas larguras lógicas de 360, 500 e 700, incluindo uma unidade acima e abaixo. Testar escalas de 100%, 125% e 150%. Conferir textos longos, foco, cliques, rolagem e Aumentar/Diminuir ganho.

## PR 5 — Prototipar uma interface comum

Criar um protótipo isolado com conexão, modos e ganhos. Começar com dados simulados. Usar a mesma tela responsiva no navegador, na WebView local do Android e em um teste com WebView2 no Windows. Preservar o K do aplicativo, as fotos dos produtos, a estética e as fotos por estado.

Cada plataforma deve informar quais controles oferece. O navegador mantém Web Serial. Android mantém permissões, Bluetooth, mídia e notificações nativas. Windows mantém a comunicação em Rust. A interface envia ações nomeadas e recebe estados e resultados. Restringir a ponte nativa aos arquivos locais empacotados e às ações previstas.

- Distinguir Bluetooth desligado, aparelho desconectado, áudio conectado, leitura em curso, pronto e falha de leitura.
- Exibir o modo confirmado pelo comando com sua origem. Uma leitura independente do modo atual ainda precisa de validação.
- Mostrar bateria indisponível quando faltar informação. Identificar valor em cache. Testar o intervalo de um minuto em primeiro plano.
- Descartar respostas de sessões anteriores e impedir comandos duplicados. Aplicar ajustes lembrados somente ao mesmo fone, com a opção ativa. Comparar ganhos antes da escrita.
- Preservar a distinção entre restaurar ganhos e redefinir o dispositivo de fábrica.

**Critério de conclusão.** Testar tela móvel de 320 e 360 px, tablet e desktop, fonte ampliada, teclado e leitor de tela. Comparar cinco aberturas por versão na mesma máquina, mediana de tempo até interação, memória em repouso, CPU ociosa, tamanho instalado e dependências. Testar instalação limpa, abertura offline dos apps e navegador incompatível.

## PR 6 — Decisão por plataforma

Site e Android compartilham componentes web. Manter o Windows em Rust com egui e testar a paridade de traduções, regras visuais e comportamento.

## Migração Android para Kotlin — código concluído

A beta 3 concluiu a migração de AncIdentity, MainActivity, ciclo de vida, Bluetooth e ponte JavaScript. Mídia e notificações já usavam Kotlin.

**Critério de conclusão.** Validar compilação, lint, testes, instalação sobre a versão anterior e reconexão física. Preservar o identificador do pacote, certificado, permissões e preferências. Confirmar que a migração mantém os comandos enviados ao fone e a interpretação das respostas.

## Validação e retorno

Em cada PR, registrar cenários aprovados, falhas e pendências. Rodar os testes web, Android e Rust aplicáveis conforme o roteiro. Conferir que cancelar um diálogo interrompe a ação e que repetir uma conexão não duplica gravações. Testar ajustes lembrados ligados e desligados.

Manter cada alteração reversível por PR. Em caso de regressão, reverter a etapa afetada e repetir o roteiro. Para corrigir um APK já distribuído, gerar nova compilação com código de versão superior e a mesma assinatura. Manter a pesquisa de firmware e o coletor experimental em seu projeto separado.
