# Compilação e testes

[Read in English](COMPILACAO.en.md)

[Traduções / Translations](TRADUCOES.md)

## Windows

Use Rust para o alvo `x86_64-pc-windows-msvc`, os componentes C++ do Visual Studio Build Tools e o Windows SDK. Na raiz do repositório:

```powershell
cargo test --locked --manifest-path Kuba-Audio-Windows/Cargo.toml
cargo build --release --locked --manifest-path Kuba-Audio-Windows/Cargo.toml
```

Saída: `Kuba-Audio-Windows/target/release/KUBA_Audio_Nativo.exe`. A dependência Rust de suporte está no próprio repositório.

## Android

Use JDK 17 ou superior, Gradle 8.9, SDK Android API 35 e Build Tools 35. Execute em `Kuba-Control-Android`:

```powershell
gradle :app:assembleDebug :app:assembleRelease :app:testDebugUnitTest :app:lintDebug
python tests/VERIFICAR_PROJETO.py
python tests/verify_sdk_packaging.py app/build/outputs/apk/release/app-release.apk
```

O build local também pode ser iniciado por `COMPILAR_APK_WINDOWS.bat`. O APK distribuído é o de `release`, assinado com chave de desenvolvimento. Uma compilação com outra chave usa certificado diferente e não pode atualizar a instalação existente diretamente.

## Site

O GitHub Pages publica a pasta `docs/` de `main`. Não há etapa de compilação web. Para verificar o protocolo, use Node.js 22 ou mais recente na raiz:

```powershell
node --test tests/*.test.mjs
python -m http.server 8000 --directory docs
```

Abra `http://localhost:8000/controles/` no Chrome. O painel usa o contexto seguro de localhost ou HTTPS. Emparelhe o fone no sistema e selecione sua porta SPP. A validação automatizada usa um transporte simulado. `node tests/web-browser.cjs` exercita a página inteira com um fone simulado e exige `playwright-core` e o Chrome. Repita com o fone físico em cada plataforma e confirme separadamente a aplicação dos ganhos.

## Teste com o fone

Emparelhe o fone no sistema, confira os três modos, leia os ganhos e confirme a leitura após cada alteração. Ative **Lembrar ajustes**, reconecte e compare os valores. Teste mídia e volume. No Android, valide a notificação com o app em segundo plano, a animação nos dois sentidos e a confirmação antes de exportar diagnóstico. No Windows, confira a bateria disponível e a exportação dos dados ANC. Registre modelo, sistema e revisão ao comparar resultados de unidades diferentes.

## Teste de interface sem telefone

Depois de gerar o APK debug, execute `node tests/controls-browser.cjs` na raiz do repositório com Google Chrome e o módulo Node `playwright-core` disponível. O teste abre a página do site e os arquivos locais gerados pelo Gradle em português e inglês. A ponte Android é simulada. O teste verifica controles, reconexão, bloqueio de script inserido e largura da página entre 320 e 1100 px. Ele não acessa o fone nem mede o consumo do celular.
