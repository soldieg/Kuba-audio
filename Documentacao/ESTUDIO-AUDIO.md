# Funções do Kuba Audio

Vale para a versão 1.4.0, no Windows e no Android. A versão web tem parte das funções: veja [Novidades](NOVIDADES.md). As funções marcadas como experimentais e o uso com o fone real ainda precisam de validação.

## Organização da tela

Quatro botões: **ANC**, **Transparência**, **Equalização** e **Perfis**. Abaixo deles ficam os controles de **mídia**. No fim, o botão **Experimental** reúne diagnóstico, vozes do fone, curvas de ANC, opções de acesso rápido e **Restaurar tudo**.

## Conexão e modos

- O aplicativo conecta quando o fone aparece no sistema. No Android, tocar em **Conectado** desconecta.
- **Lembrar ajustes** devolve o último modo escolhido e os ganhos confirmados na reconexão. É preciso que o aplicativo ou o painel de notificação esteja ativo.
- A **sequência** define quais modos o botão de alternar usa e em que ordem. Ela não muda o toque no fone.

## ANC e transparência

- O ganho aceita até cinco casas decimais. Cancelamento vai de −30 a +3 dB. Transparência vai de −30 a 0 dB.
- **Ganho por lado** muda esquerdo e direito separados.
- **Achar o melhor ganho** percorre uma faixa em passos. Pare quando o ruído sumir mais. **Cancelar** devolve o valor anterior.
- O teste de microfone compara o sinal que chega ao celular ou computador. Ele mede o sinal digital, não a pressão dentro do ouvido, e o sistema pode escolher outro microfone.

## Equalização

O equalizador muda o som no celular ou no computador antes de chegar ao fone. Nada é gravado no fone.

| Recurso | Descrição |
| --- | --- |
| Bandas | 10, 15 ou 31, de −12 a +12 dB |
| Lados | Dois juntos, esquerdo ou direito |
| Desenhar | Fica travado até você ligar, para não mudar a curva sem querer |
| Desfazer e refazer | Voltam cada mudança |
| Presets | Podem ser gravados por cima. **Padrão** devolve o original de fábrica |
| JSON | Copia a curva entre Android, Windows e outras pessoas |
| Curva base | Importa uma curva de referência. Sem importação, a base é 0 dB |
| Teste auditivo | Toca tons por lado e sugere um ajuste. Não é exame médico |

Não foi encontrada uma medição pública da resposta de frequência do Mali 2. Por isso o aplicativo não mostra uma curva de fábrica inventada.

**No Android 9 ou superior**, o aplicativo usa o efeito global do sistema. O Google considera esse recurso obsoleto e alguns celulares podem recusá-lo. A tela informa quando isso acontece. O volume de entrada baixa no mesmo valor do maior reforço, para evitar distorção.

**No Windows**, o equalizador usa o [Equalizer APO](https://sourceforge.net/projects/equalizerapo/), um programa gratuito que precisa ser instalado à parte. Na instalação, marque o Mali 2 e reinicie o computador. O Kuba Audio grava somente o arquivo `kuba_mali2.txt` e acrescenta uma linha ao `config.txt`, com cópia do original em `config.antes-do-kuba.txt`.

## Perfis

- Quatro perfis guardam modo e ganhos: Escritório, Rua, Academia e Transporte.
- O histórico guarda os últimos ganhos. Escolher um item prepara o valor. Ele só vai ao fone quando você aplica.
- **Perfil automático:** ligue um aplicativo a um perfil de ganhos, a um equalizador ou aos dois. Quando o aplicativo para de tocar, o ajuste anterior volta. No Android, o recurso pede acesso às notificações para saber qual aplicativo está tocando.

## Acesso rápido

| Plataforma | Recurso |
| --- | --- |
| Android | Widget na tela inicial, painel na notificação e botão nas configurações rápidas |
| Windows | Ícone perto do relógio, com modos, perfis e equalizador. Atalhos Ctrl+Alt+M e Ctrl+Alt+E, desligados de fábrica |

## Diagnóstico

**Diagnóstico completo** confere conexão, ganhos, filtros e modos, e compara com a unidade de referência. Durante o teste, o modo muda.

**Enviar como problema** e **Compartilhar minha configuração** abrem uma Issue do GitHub já preenchida. Nada é enviado antes de você revisar e confirmar no site. Uma Issue é pública.

## Vozes do fone

Trocar o modo pelo aplicativo não toca voz. A voz do toque no fone, o volume dela e os avisos de conexão ficam no firmware. Não há comando conhecido para mudar isso.

## Curvas de ANC

As curvas são experimentais. A edição é uma prévia no aplicativo e não grava os filtros no fone. Veja [todas as funções conhecidas do fone](FUNCOES-DO-FONE.md).

## Validação local

- Em Kuba-Audio-Windows, execute `cargo test` e `cargo clippy --all-targets -- -D warnings`.
- Em Kuba-Control-Android, execute as tarefas Gradle `:app:testDebugUnitTest :app:lintDebug :app:assembleDebug`.
- Na raiz, execute `node --test tests/*.test.mjs`. Após montar os assets Android, use Chrome e playwright-core com `node tests/controls-browser.cjs` e `node tests/studio-browser.cjs`. A ponte Bluetooth é simulada. Use KUBA_TEST_SITE=1 somente para incluir o site com os controles compartilhados bilíngues.
