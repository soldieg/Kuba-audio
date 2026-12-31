# Traduções do Kuba Audio / Kuba Audio translations

## Português

1. Para corrigir um texto comum, edite a chave em `docs/controles/shared/pt.js` ou `en.js`. O Gradle empacota esses arquivos no APK. Compile a partir do repositório completo.
2. Para um novo idioma, copie o catálogo e ajuste a seleção em `audio-ui.js`. Carregue o arquivo nos dois HTMLs e amplie a lista de idiomas dos testes. Acesse o painel com `?lang=en` ou `?lang=pt-BR`. Na ausência de um idioma aceito, use português.
3. No Android, copie `app/src/main/res/values/strings.xml` para a pasta de idioma em `Kuba-Control-Android`. Registre o idioma em `res/xml/locales_config.xml`. Mantenha parâmetros como `%1$s` e a ordem dos oito ganhos. Traduza também as descrições acessíveis.
4. No Windows, consulte `Kuba-Audio-Windows/src/locale.rs`. Para forçar um idioma durante o teste, defina `$env:KUBA_LANG='en'` ou `$env:KUBA_LANG='pt-BR'` antes de iniciar o EXE. Um novo idioma precisa de um conjunto Strings e de uma entrada na seleção do idioma.
5. Execute `node --test tests/*.test.mjs`, `python -X utf8 Kuba-Control-Android/tests/VERIFICAR_PROJETO.py` e os [testes de compilação](COMPILACAO.md). Anexe ao PR capturas da tela estreita e larga, com um ganho como −17,50 dB e uma mensagem de erro. Preserve comandos, números internos e identificadores.

## English

1. Edit shared text in `docs/controles/shared/pt.js` or `en.js`. Gradle bundles these files in the APK. Build from the complete repository.
2. To add a language, copy a catalog, extend language selection in `audio-ui.js`, load the file in both HTML pages and update the tests. Check `?lang=en` and `?lang=pt-BR`. Unsupported languages default to Portuguese.
3. In `Kuba-Control-Android`, copy `app/src/main/res/values/strings.xml` to the matching locale folder. Register the locale in `res/xml/locales_config.xml`. Preserve parameters such as `%1$s` and the order of the eight gains. Include accessibility labels.
4. See `Kuba-Audio-Windows/src/locale.rs`. Set `$env:KUBA_LANG='en'` or `$env:KUBA_LANG='pt-BR'` before launching the EXE. Add a Strings instance and locale selection for a new language.
5. Run `node --test tests/*.test.mjs`, `python -X utf8 Kuba-Control-Android/tests/VERIFICAR_PROJETO.py` and the [build checks](COMPILACAO.en.md). Include narrow and wide screenshots showing a value such as −17.50 dB and an error message in your PR. Keep commands, internal values and identifiers stable.

## Mensagens técnicas / Technical messages

Os códigos de falha em AncIdentity.kt usam DeviceMessages.kt e os recursos strings.xml. No Windows, a escolha de idioma está em Investigacao_Firmware_Mali2/Aplicativo_Windows/src/language.rs. Os textos do controlador usam text e localized! com argumentos verificados pelo compilador. Preserve as chaves do protocolo ao traduzir.

AncIdentity.kt error codes map to strings.xml through DeviceMessages.kt. Windows language selection lives in Investigacao_Firmware_Mali2/Aplicativo_Windows/src/language.rs. Controller messages use text and localized! with compiler-checked arguments. Keep protocol keys stable when translating.
