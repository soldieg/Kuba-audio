# Estúdio de áudio do Mali 2

## O que muda no fone

O editor musical mantém dois ajustes A/B e presets locais. Para trocar uma curva entre Windows e Android, exporte os dez valores em JSON e importe o texto no outro aplicativo. A curva plana é `[0,0,0,0,0,0,0,0,0,0]`. Cada valor representa um ganho inteiro de −12 a +12 dB, dos graves aos agudos. A edição não processa o áudio em reprodução. A escrita do EQ musical no DSP continua indisponível.

Os quatro perfis de ANC e transparência guardam pares de ganhos. Selecionar um perfil prepara os valores. Confira os dois ganhos antes de aplicar. O histórico guarda até 12 pares e não serve como backup do firmware. A curva dos filtros é uma prévia local. Sua escala horizontal indica a frequência dividida pela taxa de amostragem do filtro. Converter para Hz exige conhecer essa taxa.

## Comparar o microfone

Grave cinco segundos para referência. Mantenha entrada, posição e distância. Repita o mesmo som e compare nível médio, pico e espectro. Os valores em dBFS medem o sinal digital. Eles não medem diretamente a pressão sonora dentro do ouvido. Verifique a entrada indicada pelo sistema. O Android pode usar o microfone do telefone. A gravação fica em memória e não alimenta o ANC.

## Validação local

- Em Kuba-Audio-Windows, execute `cargo test` e `cargo clippy --all-targets -- -D warnings`.
- Em Kuba-Control-Android, execute as tarefas Gradle `:app:testDebugUnitTest :app:lintDebug :app:assembleDebug`.
- Na raiz, execute `node --test tests/*.test.mjs`. Após montar os assets Android, use Chrome e playwright-core com `node tests/controls-browser.cjs` e `node tests/studio-browser.cjs`. A ponte Bluetooth é simulada. Use KUBA_TEST_SITE=1 somente para incluir o site com os controles compartilhados bilíngues.
