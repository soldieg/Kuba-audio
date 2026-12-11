# Cuba Audio — Diagnóstico ADB/HCI para Kuba Mali 2 (Android)

## Por que esta ferramenta existe

O Android confirmou SPP/RFCOMM, mas o RCSP não havia sido inicializado devido a dependências ausentes no nosso APK. Esta frente fornece evidências que distinguem conexão, autenticação e respostas do dispositivo.

## 1. Caminho simples: coleta guiada USB (sem root)

1. Ative **Opções do desenvolvedor > Depuração USB** no Android.
2. Conecte o celular ao computador e autorize a chave RSA na tela do aparelho. Utilize um computador confiável.
3. No Windows, execute **`COLETAR_ADB.bat`**. O script procura `adb.exe` do Android SDK ou oferece baixar o pacote oficial Google Platform Tools.
4. Mantenha o Mali 2 conectado ao Android. Na interface do Cuba Audio, habilite *log técnico JieLi (ADB)* somente se desejar detalhes internos do SDK; esses registros podem conter dados sensíveis de autenticação.
5. Teste **Conectar SDK JieLi** e **Consultar RCSP** sem manter a porta SPP pura aberta.
6. Pressione Enter no terminal do Windows: são gerados `cuba_audio_logcat_filtrado.txt`, `bluetooth_dumpsys_trechos.txt` e `contexto_android.json` em `diagnosticos_ADB/`.

O script **não necessita root** nem lê contatos, mídia, mensagens, ou arquivos particulares do celular. A captura completa de bugreport é separada e pede confirmação explícita, pois o bugreport contém informações sensíveis de outros aplicativos e dispositivos.

## 2. Captura Bluetooth HCI para análise RFCOMM e AVDTP

1. Em **Opções do desenvolvedor** do Android, habilite **Bluetooth HCI snoop log**. Alguns fabricantes oferecem níveis OFF, FILTERED e FULL; prefira completo se disponível e se aceitar a coleta local.
2. Refaça uma conexão com o Mali 2 e execute a ação no Cuba Audio. Bluetooth ligado e música reproduzindo ajudam a verificar os protocolos da sessão.
3. Execute o script ADB e aceite, se desejar, a coleta sensível `adb bugreport`.
4. De dentro do ZIP do bugreport, localize um `btsnoop_hci.log` se o fabricante o incluir. Em alguns Androids, só há a representação compactada `btsnooz`, que exige `btsnooz.py` do AOSP; não assuma que sempre exista um arquivo H4.
5. Analise o **btsnoop original** localmente: `python tools/ANALISAR_BTSNOOP.py "CAMINHO\btsnoop_hci.log" --output resumo_hci.json`.

O analisador lê BTSnoop **H4, datalink 1002**. Identifica o MAC do Mali 2 em eventos HCI `Connection Complete` e contabiliza ACL somente do respectivo *connection handle*, sem armazenar os payloads. Registra indícios de SDP, RFCOMM/SPP, AVCTP/AVRCP, AVDTP/A2DP, AT/HFP e padrões de enquadramento FE DC BA. **Não decodifica codec A2DP negociado nem reconstrói fragmentos L2CAP**, e os marcadores não comprovam autenticação RCSP. Wireshark é a ferramenta apropriada para interpretação profunda de negociações AVDTP, RFCOMM e SDP.

## 3. Fontes de referência que de fato ajudam

- https://source.android.com/docs/core/connect/bluetooth/verifying_debugging — AOSP: `adb shell dumpsys bluetooth_manager`, ativação HCI e `btsnooz.py`
- https://developer.android.com/studio/debug/dev-options — depuração USB e HCI
- https://github.com/Jieli-Tech/Android-JL_Bluetooth — SDK JieLi, configurações SPP/RCSP/autenticação e logs
- https://doc.zh-jieli.com/Apps/Android/jielihome/en-us/master/development/api/basic_func_api.html — consultas de sistema e identificação
- https://github.com/duhow/nobita — alternativa de captura HCI pelo próprio Android com Shizuku, **apenas** se o telefone expuser `btsnoop_net`; não é universal
- https://github.com/regnirof/hciparse — parser btsnoop/pklg e ferramentas ADB (antigo, referência)
- https://github.com/devk-op/btsnoop-parser — analisador Python de BTSnoop/AVRCP/HFP, avalie versão/licença
- https://www.wireshark.org — decodificação extensa de Bluetooth, AVDTP e RFCOMM
- https://github.com/librepods-org/librepods — exemplo de app proprietário para outro fabricante; **o protocolo Apple não serve para o Kuba Mali 2**

## 4. Limites de segurança e de evidência

- Não altere credenciais Bluetooth, chaves do pareamento, autenticação RCSP, configurações ocultas do firmware nem execute OTA.
- Android e Windows possuem camadas de permissões: sem root e sem permissões privilegiadas não é possível ler arbitrariamente a memória/firmware de um fone.
- Bateria individual esquerda/direita/estojo somente pode ser afirmada a partir de metadados Android reais ou resposta TWS confirmada; a bateria geral de 60% não representa três baterias.
- Uma conexão aberta SPP com 0 bytes de RX não é falha por si só: o periférico pode esperar comandos válidos e autenticação. O SDK fornece o caminho documentado para testá-los.
- Nunca compartilhe um `adb bugreport` completo ou um BTSnoop bruto sem revisar: eles podem conter dados privados, endereços de outros dispositivos, dados do tráfego e segredos de pareamento.

## 5. Identificação adicional pelo HCI: LMP Remote Version

Se o bugreport incluir o evento HCI **Read Remote Version Information Complete** para a conexão do MAC do Mali 2, o analisador extrai `lmpVersion`, `manufacturerCode` e `lmpSubversion`. O código de fabricante Bluetooth SIG **`0x05D6` significa Zhuhai Jieli Technology Co., Ltd.**. Esse par de versão/subversão é uma pista técnica sobre a pilha/controlador, **não o número exato do chip, versão completa de firmware, nome comercial ou confirmação de todos os recursos RCSP**.

Referências: https://www.bluetooth.com/specifications/assigned-numbers/ e https://www.bluetooth.com/wp-content/uploads/Files/Specification/Assigned_Numbers.pdf .