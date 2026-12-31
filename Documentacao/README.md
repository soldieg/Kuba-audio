# Investigação do Kuba Mali 2

[Read in English](README.en.md) · [Novidades e estado das funções](NOVIDADES.md) · [Todas as funções do fone](FUNCOES-DO-FONE.md) · [Compilação e testes](COMPILACAO.md)

Esta documentação registra o que foi reproduzido na unidade do mantenedor. A documentação da fabricante descreve o produto comercial. As capturas e respostas de bancada descrevem a unidade testada. O código dos aplicativos mostra quais operações chegaram às versões distribuídas.

## Como a investigação avançou

1. **Identidade e transporte.** Comparamos a lista de dispositivos emparelhados, serviços Bluetooth Classic e saídas de áudio. O Windows mostrou a porta serial `JL_SPP`. A abertura de RFCOMM confirmou o transporte. As consultas pelo SDK RCSP da JieLi não produziram uma sessão de aplicação confirmada nessa unidade. Por isso o controle atual usa as respostas da interface de diagnóstico ANC.
2. **Identidade do protocolo.** A consulta `0x04` retornou a versão ANC `V2.1.1`, e a consulta `0x39` retornou `0x07`, interpretado como família JieLi JL710N. Conferimos cabeçalho, sequência, comprimento e CRC‑16 antes de aceitar o retorno. O painel web exige ambos os valores antes de liberar controles. O perfil é uma verificação de compatibilidade e não identifica uma unidade individual ou a versão comercial do firmware.
3. **Modos acústicos.** Comparamos os três estados acionados pelo fone e pelo app. A resposta de aceitação da operação, junto da mudança audível, confirmou Normal, Cancelamento e Transparência. O estado na tela parte da última troca confirmada pelo app. Uma leitura independente do modo ativo continua em aberto.
4. **Ganhos por lado.** Lemos os valores iniciais, alteramos campos conhecidos e os lemos novamente. O controle de Cancelamento ajusta os ganhos de avanço (FF), enquanto Transparência usa campos próprios. A restauração usa os valores de referência da unidade. Os controles também podem guardar modo e ganhos localmente para a próxima conexão do mesmo fone.
5. **Dados e relatórios.** A bateria agregada vem do sistema operacional quando pode ser atribuída ao fone. Dados de identidade e ganhos confirmados vêm da sessão ANC. Nos aplicativos, a leitura de curvas ANC recupera coeficientes observados na unidade. Esses coeficientes são distintos do equalizador de música. O relatório Android é gerado após confirmação e salvo pelo seletor de arquivos.
6. **Mídia e notificações.** O Windows usa as sessões de mídia e os controles de volume do sistema. No Android, o card envia comandos de mídia e volume do telefone. A notificação de conexão é acionada pelo evento Bluetooth A2DP e não mantém um serviço residente. A permissão para publicar o aviso é independente do acesso a sessões de mídia de terceiros.
7. **Modo Jogo.** O manual descreve segurar o fone esquerdo por três segundos. A análise passiva de HCI, L2CAP e AVDTP distinguiu sinalização e fluxo de mídia, mas não encontrou uma medida de atraso atribuível ao modo. A investigação também não confirmou um comando compatível para ativá-lo pelo computador. A [página do Modo Jogo](MODO-JOGO.md) detalha os ensaios e traz o código de inspeção offline.
8. **Equalização e demais funções.** A curva de resposta publicada pela Kuba é uma medição acústica do produto. Os coeficientes ANC exportados são dados do cancelamento. A leitura e gravação do EQ interno de música, bateria por lado, bateria do estojo, redução de vento e configuração de multiponto continuam sem confirmação pelo app. Alguns ensaios de funções desconhecidas produziram alterações temporárias no áudio. Esses ensaios não fazem parte dos fluxos de instalação e uso.

9. **Arquivos e parâmetros.** Em dezembro de 2026, a leitura revelou um banco de filtros de 496 bytes e um arquivo de ganhos e opções de 236 bytes. Consultamos os parâmetros de `0x00` a `0xFF`. O fone respondeu aos ganhos e à calibração dos microfones, e recusou os demais. Os nomes vêm do SDK público do chip e não provam o que a fabricante compilou.
10. **Limites do canal.** Não há comando conhecido para vozes, equalizador interno, Modo Jogo ou ordem dos modos no toque. O fone também não avisa quando o modo muda pelo toque. O equalizador da beta age no computador ou no celular.

A lista completa está em [Todas as funções conhecidas do fone](FUNCOES-DO-FONE.md).

## Referência das funções identificadas

| Função | Evidência | Estado no aplicativo |
| --- | --- | --- |
| Normal, ANC, Transparência | Operações ANC `0x13`, `0x14` e `0x15` com retorno conferido e mudança audível | Windows, Android e Web |
| Gravação e leitura de ganhos | `0x29` grava por campo, `0x2A` lê por campo, `0x2C` leu a tabela na bancada | Controles dos dois lados no Windows, Android e Web |
| Identidade ANC | `0x04` lê a versão e `0x39` lê o código da família | Compatibilidade em Android e Web. Consultas disponíveis no Windows |
| Tamanho dos coeficientes | `0x30` informou o tamanho em bytes | Diagnóstico em bancada |
| Dados de curvas ANC | Leitura por arquivo observada com `0x34` e `0x35` | Windows e Android |
| Bateria geral | Propriedade do dispositivo no Windows ou dado atribuível no Android, quando disponível | Windows e Android |
| Volume e reprodução | APIs de mídia do sistema operacional | Windows e Android |
| Modo Jogo | Gesto documentado pela fabricante. Controle por software e ganho de latência ainda não confirmados. | Pesquisa |
| EQ interno | A curva acústica publicada é referência externa. Acesso a presets e bandas do fone ainda não confirmado. | Sem comando conhecido. A beta equaliza no computador ou no celular |
| Bateria por lado e estojo, modo ativo, gestos configuráveis, vento e multiponto | Sem leitura ou controle validado na unidade. Multiponto e gestos físicos constam nas fontes do fabricante. | Pesquisa |
| Versão comercial do firmware | A identificação ANC informa protocolo e família, sem confirmar esse campo. | Desconhecida |

## Controle pelo navegador

O [painel web](https://soldieg.github.io/Kuba-audio/controles/) usa HTTPS e Web Serial por Bluetooth Classic. O seletor do navegador lista portas SPP de dispositivos emparelhados. O código consulta versão e família antes de enviar qualquer alteração, confere cada ganho por leitura e tenta restaurar os valores anteriores se uma alteração falhar. Os limites são os do app Android, de −30 a +3 dB para ANC e de −30 a 0 dB para transparência.

O painel permite trocar modos, ler e restaurar ganhos, exibir a identidade ANC e exportar diagnóstico local. O navegador não fornece ao painel as APIs dos apps para bateria, mídia do sistema ou identificação estável do mesmo fone para reaplicação automática. Os controles de modo apresentam a última ação confirmada na sessão. Os downloads nativos continuam na página inicial.

O Chrome oferece essa API no computador desde a versão 117 e no Android desde a 138. A disponibilidade da porta depende da versão, do sistema e de como o fone foi emparelhado. [Chrome no computador](https://developer.chrome.com/blog/serial-over-bluetooth) · [Chrome no Android](https://developer.chrome.com/release-notes/138#web_serial_over_bluetooth_on_android)

Implementações: [Windows](../Kuba-Audio-Windows/src), [biblioteca de suporte Windows](../Investigacao_Firmware_Mali2/Aplicativo_Windows/src), [Android](../Kuba-Control-Android/app/src/main/java/com/mali2/inspector), [protocolo web](../docs/controles/anc.mjs) e [interface web](../docs/controles/controls.mjs).

## Fontes

- Kuba Audio, [página do Mali 2](https://kuba.audio/products/mali-2), [manual do Mali 2](https://cdn.shopify.com/s/files/1/0792/7614/7003/files/manual-kuba-mali2.pdf?v=1768240454) e [suporte](https://kuba.audio/pages/suporte). Recursos públicos do produto e gestos. A arte de apresentação usa as imagens do projeto e as marcas da Kuba para identificar o produto.
- JieLi, [Android JL Bluetooth SDK](https://github.com/Jieli-Tech/Android-JL_Bluetooth). Referência de RCSP usada nos ensaios históricos.
- Bluetooth SIG, [A2DP](https://www.bluetooth.com/wp-content/uploads/Files/Specification/HTML/a2dp_v1-4-1_1752513648/A2DP_v1.4.1/out/en/index-en.html). Perfil de áudio e relato de atraso. Wireshark, [campos AVDTP](https://www.wireshark.org/docs/dfref/b/btavdtp.html), para interpretar as capturas.
- Microsoft, [sessões de mídia do Windows](https://learn.microsoft.com/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionmanager). Android Developers, [Bluetooth A2DP](https://developer.android.com/reference/android/bluetooth/BluetoothA2dp), [permissão de notificações](https://developer.android.com/develop/ui/views/notifications/notification-permission), [sessões de mídia](https://developer.android.com/reference/android/media/session/MediaSessionManager) e Google, [orientações do Play Protect](https://developers.google.com/android/play-protect/warning-dev-guidance).
- [Documentação histórica preservada](../Legado/README-INDICE.md) e ensaios de bancada do mantenedor em Windows e Android. As capturas brutas ficam na estação de teste.
