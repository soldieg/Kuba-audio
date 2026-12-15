# ANC adaptativo e canais de atualização

## Ensaio experimental

Conecte apenas um Mali 2 e selecione Normal ou ANC no aplicativo. Em Microfone, inicie **ANC adaptativo · 60 s**. Permaneça com a janela aberta. No Android 12 ou superior, autorize o microfone e mantenha a tela ativa. Para interromper, use Parar ou Cancelar. O último modo fica selecionado.

O Windows procura uma única entrada com o nome Kuba Mali 2. No Android, o endereço Bluetooth da entrada de comunicação precisa coincidir com o fone conectado. Se o sistema ocultar o endereço, a função poderá ficar indisponível. A gravação comum de 5 s continua independente e pode usar outra entrada.

A cada segundo, o app calcula RMS em dBFS. Quatro segundos consecutivos de −35 a −3 dBFS solicitam ANC quando em Normal. Dez segundos de −85 a −50 dBFS solicitam Normal quando em ANC. Leituras fora dessas faixas reiniciam a contagem. O teste não guarda gravações. Nenhuma alteração de coeficientes, ganho ou firmware é necessária.

São limites experimentais. O microfone de chamadas pode filtrar o ambiente, aplicar ganho automático e responder à voz. A rota de chamadas pode alterar a qualidade da música. O cancelamento é feito pelo próprio fone. A medição não comprova a atenuação dentro do ouvido.

Para validar, compare 15 s de ambiente quieto, 15 s de ruído constante moderado e 15 s de silêncio relativo. Anote os níveis e os modos. Repita falando para avaliar falsos positivos. Teste a interrupção e a perda de conexão antes de adotar o recurso.

## Windows

Compile em x64 com `cargo build --release --locked` em Kuba-Audio-Windows. Use PowerShell 7 e o Windows SDK. Para testar o empacotamento sem publicar, execute nessa pasta:

```powershell
./Empacotar-Atualizacoes.ps1 -BaseUrl https://example.invalid/kuba -Publisher CN=KubaAudioTest -Output "$env:TEMP/kuba-msix"
```

Para distribuição, use um endereço HTTPS estável e os parâmetros -Publisher e -Thumbprint do certificado de assinatura confiável instalado no usuário atual. O script assina e verifica o MSIX. Mantenha o mesmo nome de pacote e editor. A versão 0.2.9-beta.6 corresponde a 0.2.9.6. A versão estável usa revisão 65535. Aumente a versão base para iniciar outra série de betas.

Publique primeiro o MSIX, depois KubaAudio.appinstaller no mesmo endereço. Use os tipos application/msix e application/appinstaller. A instalação inicial deve ser pelo .appinstaller. A verificação ao abrir tem intervalo mínimo de seis horas, com tarefa adicional em segundo plano. O EXE portátil anterior não participa do canal. Antes da migração, exporte os presets e valide o acesso Bluetooth e a persistência na versão instalada.

## Android

Gere o AAB com a tarefa Gradle `:app:bundleRelease`. Assine o AAB com a chave de upload do aplicativo via Android Studio ou jarsigner. Não inclua chaves ou senhas no Git. Confira o applicationId com.mali2.inspector e incremente o versionCode a cada publicação (atual 137). Envie ao teste interno do Google Play, habilite o Play App Signing e valide uma atualização entre duas versões com o mesmo identificador e certificado de distribuição.

Cada participante precisa instalar a versão do canal e habilitar atualizações automáticas no Google Play. A versão debug pode ter assinatura incompatível. Nesse caso, exporte os presets antes de remover o APK antigo. A desinstalação apaga dados locais. O APK de teste e o AAB sem assinatura não ativam atualizações.
