# Cuba Audio v1.1.0 — observabilidade, bateria separada e firmware

**Situação:** APK debug compila no GitHub Actions. Firmware/RCSP só é confirmado após resposta real do fone.

## Mudanças v1.1.0
- Consulta de perfis de áudio A2DP/HFP pelo Android (conectado, reproduzindo). Não equivale a codec negociado.
- Resumo na interface de bateria geral Android, esquerda/direita/estojo e origem da leitura.
- Bateria separada: primeiro RCSP TWS (`ADVInfoResponse`); fallback opcional para metadados Android (@SystemApi, pode ser bloqueado). `?` significa indisponível, nunca 0 inventado.
- Campos de firmware/identificação apenas se o SDK ou metadado Android realmente responder; fontes distintas.
- Registros explícitos de confirmação RCSP, `appVersion` real e relatório `deviceMeasurements`.
- Separa estado atual SPP de resultado histórico de abertura, corrigindo a ambiguidade do JSON antigo.
- Timeout de diagnóstico de 20 segundos quando o SDK não confirmar uma conexão.
- Os testes de gestos não podem mais se sobrepor: janela de 3 segundos por gesto, evitando falsas correlações.
- Erros do SDK com causas encadeadas, para permitir resolver próximos bloqueios.
- Mantém conexão raw SPP somente leitura separada da sessão do SDK.

## Prova de origem das informações
- **Android geral**: último percentual que o sistema conhece; pode estar desatualizado.
- **Android metadado experimental**: keys 10/11/12 correspondem às baterias esquerda/direita/estojo; `BluetoothDevice.getMetadata` é API de sistema restrita e pode não ser acessível em Android de terceiros.
- **RCSP TWS**: `ADVInfoResponse` com getter de cada lado e estojo, mostrado apenas após callback `onSuccess` com objeto não nulo. A existência dos campos no SDK não garante que o dispositivo os preencha.
- **RCSP ID**: solicitação `requestDeviceInfo`; versão interna somente quando realmente informada.
- **SPP**: abertura RFCOMM não significa autenticação RCSP, e RX=0 é esperado sem comandos.

## Próximo teste correto
1. Instale a nova versão do APK e faça a seleção do Mali 2.
2. **Não execute SPP puro** (já foi comprovado).
3. Execute diretamente **Conectar com SDK JieLi — SPP + autenticação**.
4. Confira `RCSP_SDK`, `RCSP_TRANSPORTE` e, quando permitido, `Consultar RCSP`.
5. Salve o JSON e envie o novo relatório com `appVersion: 1.1.0`.

Não há OTA, comandos de configuração, controle forçado de ANC ou varredura de serviços proprietários.

## Referências
- https://github.com/Jieli-Tech/Android-JL_Bluetooth
- https://doc.zh-jieli.com/Apps/Android/jielihome/en-us/master/development/function/tws_func.html
- https://developer.android.com/guide/app-compatibility/restrictions-non-sdk-interfaces

---

# Cuba Audio — Inspector Bluetooth Android para Kuba Mali 2

**Estado:** fonte publicada para compilação no GitHub Actions. O APK só deve ser considerado instalável se o workflow terminar com sucesso. O suporte RCSP do fone ainda é experimental.

# Mali 2 Inspector Android v1.0 — APK Android nativo + SDK oficial JieLi

**Status da entrega:** código do aplicativo e scripts de compilação completos. **Não há APK compilado neste ZIP**, porque o ambiente de criação não possui Android SDK/Gradle e a máquina Windows conectada estava offline. O projeto **não foi compilado em um dispositivo Android real**. Não confundir os testes estáticos com validação da conexão ou do firmware.

O objetivo é avançar da identificação do serviço `JL_SPP` do **Kuba Mali 2** para um resultado binário: *SPP abre? SDK JieLi conecta? comando `requestDeviceInfo` recebe resposta?* E, após o primeiro comando aceito, buscar bateria, EQ, identificação, modos acústicos e configurações documentadas.

## Compilar o APK em Windows (rota local)

1. Instale **Android Studio** (JDK 17 integrado) e, em **SDK Manager**, instale **Android SDK Platform 35** e **Build Tools 35**. Aceite as licenças no Android Studio.
2. Extraia este ZIP em uma pasta normal. Não execute diretamente dentro do ZIP.
3. Abra **`COMPILAR_APK_WINDOWS.bat`**. O script confere o Android SDK, baixa **somente os dois AAR RCSP/autenticação** diretamente do repositório oficial da JieLi e verifica o SHA-1 de cada blob Git. Instala Gradle 8.9 se não existir. Não precisa Android Studio aberto.
4. A saída é `Mali2_Inspector_Android_v1_0_debug.apk` na raiz deste projeto. Assinado automaticamente com **chave DEBUG** da instalação do Gradle. Não serve para distribuição na Play Store.
5. Passe o APK para o celular e instale (autorize instalar app dessa fonte, se o Android solicitar), ou use `adb install -r Mali2_Inspector_Android_v1_0_debug.apk`.

Na primeira compilação, são necessárias conexões à internet para Gradle/Android, bibliotecas e dependências.

## Compilar no GitHub Actions (sem configurar SDK no Windows)

1. Crie um repositório **privado** no GitHub (evite enviar MACs e logs pessoais).
2. Suba **o conteúdo** desta pasta como raiz do repositório, incluindo `.github/workflows/build-apk.yml`.
3. Abra **Actions → Build Android APK debug → Run workflow**. Alternativamente o workflow inicia em `push` para `main`.
4. Ao concluir, abra o job e baixe o artefato `Cuba_Audio_Debug_APK`, que contém `app-debug.apk` instalável.

**A compilação pela nuvem não foi realizada aqui**. Se o workflow falhar por mudança no SDK da JieLi, a saída completa do Gradle mostrará a classe/método que precisa ser adaptado.

## Permissões pedidas

| Permissão | Quando e por quê |
|---|---|
| `BLUETOOTH_CONNECT` | Android 12+: listar dispositivos já emparelhados, ler bateria conhecida do SO, conectar por SPP. Solicitada ao abrir o app. |
| `BLUETOOTH_SCAN` (`neverForLocation`) | Android 12+: o gerenciador oficial JieLi pode precisar executar descoberta durante a conexão. Pedida somente ao escolher **Conectar SDK JieLi**. |
| `BLUETOOTH` / `BLUETOOTH_ADMIN` (`maxSdkVersion=30`) | Compatibilidade Bluetooth Classic/SDK com Android 11 ou anterior. |

**Não são pedidas:** localização, acesso a armazenamento geral, internet, SMS, contatos, microfone, notificações, acesso root, depuração USB ou acessibilidade. O diagnóstico é local; `ACTION_CREATE_DOCUMENT` permite exportar um JSON sem permissões de armazenamento. O SDK de terceiros é baixado **na compilação**, não pelo aplicativo.

## Procedimento recomendado

1. Emparelhe o Mali 2 pelo Bluetooth nas **Configurações do Android**, antes de abrir o aplicativo.
2. Abra o app e aceite **Dispositivos próximos / Conectar**. Selecione explicitamente *Kuba Mali 2*; caso vários apareçam, confira o MAC do seu próprio fone.
3. Clique **Selecionar este fone e ler dados Android**. Se `getBatteryLevel` retornar `-1`, o Android não conhece um percentual; isso não é falha RCSP.
4. Clique **Testar SPP puro — SOMENTE RECEBER**. Isso tenta abrir o RFCOMM seguro com o UUID SPP. Encerre o teste após alguns segundos. **Abrir e receber 0 bytes não comprova autenticação nem suporta RCSP.**
5. Clique **Conectar com SDK JieLi**. O app usa `BluetoothOption.PREFER_SPP`, `setUseDeviceAuth(true)` e `RCSPController.connectDevice(..., PROTOCOL_TYPE_SPP)`. O SDK gerencia sua própria negociação; não tenta burlar autenticação.
6. Quando o status indicar conexão pelo SDK, clique **Consultar RCSP**. Uma resposta válida a `requestDeviceInfo` habilita uma sequência limitada de consultas oficiais somente leitura. Sem essa resposta, o app **para** e registra o erro, em vez de insistir em comandos.
7. Para gestos, ative o monitor de áudio e marque os oito testes. Um registro de alteração de volume não demonstra ter capturado um quadro AVRCP; e o modo jogo não deve aparecer como ANC.
8. Use **Exportar relatório JSON** e envie o resultado, sem necessidade de enviar logs pessoais do telefone.

## Resultados esperados por frente

| Frente | Acesso e evidência |
|---|---|
| Emparelhamento e serviços | `getBondedDevices()` / `BluetoothDevice.getUuids()`, origem Android |
| Nível de bateria | tentativa opcional de leitura de bateria do Android (não disponível como API pública garantida no SDK 35); se `-1`, desconhecido |
| SPP | `createRfcommSocketToServiceRecord(SPP_UUID)` + `connect()`, erro ou socket aberto |
| RCSP e autenticação | SDK oficial, callback de conexão; **conexão por si só não prova autenticação** |
| Firmware e identificadores | `requestDeviceInfo()` e callback `DeviceInfo`; apenas valores realmente retornados |
| Bateria / volume / EQ internos | `getDevSysInfo()` com máscaras 0/1/4; callbacks reais `onBatteryChange`, `onVolumeChange`, `onEqChange` |
| ANC / transparência | `getCurrentVoiceMode()` e `getAllVoiceModes()`; confirmação por callback |
| Controles sensíveis e detecção | `getDeviceSettingsInfo()` → `ADVInfoResponse` se modelo suportar; gestos locais independentes |
| Modo jogo | Marcação manual e investigação de RCSP; `SysExpandFunc.isGameMode` existe no SDK genérico, mas não é prova de leitura disponível no Mali 2 |
| Codec negociado | **Não é extraído por este APK**; continua exigindo captura AVDTP/HCI válida |

## Segurança e limites

O aplicativo não possui ações de gravar EQ, trocar ANC, atualizar firmware, renomear fone, alterar teclas ou mudar configurações. Os comandos RCSP enviados são leituras solicitadas pelo usuário. Os dois transportes não devem ser usados simultaneamente: feche o SPP bruto antes do SDK.

A biblioteca JieLi é genérica, não específica da Kuba. Uma resposta válida depende do firmware reconhecer e aceitar o protocolo e a autenticação. O app pode registrar **conexão SPP aberta, SDK sem resposta**, e esse é um resultado técnico útil: a próxima investigação deve mirar na configuração da autenticação/documentação OEM, não repetir varreduras BLE.

### Referências oficiais

- Repositório e bibliotecas: https://github.com/Jieli-Tech/Android-JL_Bluetooth
- Documentação de conexão Android: https://developer.android.com/develop/connectivity/bluetooth/connect-bluetooth-devices
- Permissões Bluetooth: https://developer.android.com/develop/connectivity/bluetooth/bt-permissions
- SDK autenticado: https://doc.zh-jieli.com/Apps/Android/jielihome/en-us/master/development/import.html
- Consulta a dispositivos JieLi: https://github.com/Jieli-Tech/Android-JL_Bluetooth/blob/main/doc/JieLi_Home_SDK_V4.2.0_html_en/html/_sources/development/function/basic_func.rst.txt

## Para auditar o projeto

- `app/src/main/java/com/mali2/inspector/MainActivity.java` — interface, Bluetooth Android, socket SPP, gestos e relatórios.
- `app/src/main/java/com/mali2/inspector/JieliBridge.java` — transporte e consultas oficiais RCSP.
- `app/src/main/AndroidManifest.xml` — permissões; app sem INTERNET e sem OTA.
- `scripts/preparar_sdk_jieli.ps1` — download e hash dos dois AAR.
- `scripts/BUILD_WINDOWS.ps1` e `COMPILAR_APK_WINDOWS.bat` — build local.
- `.github/workflows/build-apk.yml` — build alternativo na nuvem.

## v1.2.0 — Depuração real via ADB, HCI e canal JieLi

A **v1.2.0** resolve a dependência AndroidX Core ausente (\`ActivityCompat\`), exibe um diagnóstico prévio das classes AndroidX, registra **contagem de RX no transporte SPP/SDK** (sem salvar payload), diferencia perfis de áudio de proxy fechado, agrega leituras repetidas e registra eventos estruturados no Logcat (\`CubaAudio\`).

**Para coletar evidências adicionais**, execute \`COLETAR_ADB.bat\` no Windows. É necessário conectar o Android por USB, ativar Depuração USB e autorizar o PC. A ferramenta procura o ADB do Android SDK ou oferece baixar o *platform-tools* diretamente do Google; requer apenas **um** dispositivo autorizado. O script inicia o aplicativo, aguarda os testes e exporta \`diagnosticos_ADB/<data>/cuba_audio_logcat_filtrado.txt\`, \`bluetooth_dumpsys_trechos.txt\` e \`contexto_android.json\`. O telefone não é roteado pela nuvem.

O botão **Ativar / desativar log técnico JieLi (ADB)** permite depuração avançada do SDK com sua autorização; os logs técnicos podem conter dados sensíveis, portanto revise antes de compartilhar. A coleta de **bugreport/HCI** é opcional e exige confirmação separada. O arquivo completo do bugreport **não deve ser compartilhado sem revisão**.

Consulte [Guia ADB e HCI](tools/GUIA_ADB_HCI.md). Para um arquivo original \`btsnoop_hci.log\` no formato H4 (datalink 1002), execute:
\`\`\`sh
python tools/ANALISAR_BTSNOOP.py caminho/para/btsnoop_hci.log --output resumo_hci.json
\`\`\`
O analisador detecta apenas conexões do MAC selecionado e metadados dos pacotes: **não descriptografa nada, não decodifica o codec negociado, não reconstitui fragmentos L2CAP e não atesta RCSP**. Seus testes sintéticos rodam no CI via \`python3 tests/TESTAR_BTSNOOP.py\`.

**Limites:** chamadas do SDK oficial só validam firmware e baterias independentes quando uma resposta verdadeira do Mali 2 é recebida. A bateria geral do sistema Android não deve ser repetida como bateria de cada lado. Uma conexão SPP não garante autenticação RCSP. Todas as consultas são deliberadamente iniciadas pelo usuário, sem OTA, comandos de gravação ou tentativas de contorno de autenticação.
