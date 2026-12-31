# Kuba Audio

[Português](#português) · [English](#english) · [Site](https://soldieg.github.io/Kuba-audio/)

## Português

O **Kuba Audio** é um aplicativo independente para ajustar o **Kuba Mali 2**, fone Bluetooth totalmente sem fio (TWS) da Kuba Audio. O projeto não tem vínculo nem colaboração com a fabricante. O desenvolvimento, a investigação e a documentação tiveram assistência de IA, com curadoria e testes humanos.

| Plataforma | Versão | Download |
| --- | --- | --- |
| Windows | 0.2.8 | [Executável (.exe)](https://github.com/soldieg/Kuba-audio/releases/download/android-v1.2.10/Kuba-Audio-Windows-0.2.8.exe) |
| Android 8 ou superior | 1.2.10 | [Aplicativo (.apk)](https://github.com/soldieg/Kuba-audio/releases/download/android-v1.2.10/Kuba-Audio-Android-1.2.10.apk) |
| Windows, beta | 0.3.0 Beta 1 | [Executável (.exe)](https://github.com/soldieg/Kuba-audio/releases/download/kuba-audio-beta.3/Kuba-Audio-Windows-0.3.0-beta.1.exe) |
| Android, beta | 1.3.0 Beta 10 | [Aplicativo (.apk)](https://github.com/soldieg/Kuba-audio/releases/download/kuba-audio-beta.3/Kuba-Audio-Android-1.3.0-beta.10.apk) |

### Estado da beta

| Situação | Funções |
| --- | --- |
| Confirmado no fone, em versões anteriores | Normal, ANC e Transparência, ganhos, leitura das curvas, bateria geral, mídia e volume |
| Novo, falta validar com o fone | Equalizador de 10, 15 ou 31 bandas, ganho por lado com cinco casas, perfis por aplicativo, widget e notificação no Android, bandeja e atalhos no Windows, diagnóstico completo |
| Experimental | ANC adaptativo, busca do melhor ganho, ajuste pelo ambiente, microfone, edição de curvas e teste auditivo |
| Sem comando conhecido | Equalizador interno, vozes do fone, Modo Jogo e bateria de cada lado |

No Windows, o equalizador exige o [Equalizer APO](https://sourceforge.net/projects/equalizerapo/), um programa gratuito. O equalizador age no computador ou no celular e nada é gravado no fone.

[Novidades por plataforma](Documentacao/NOVIDADES.md) · [O que cada função faz](Documentacao/ESTUDIO-AUDIO.md) · [Todas as funções conhecidas do fone](Documentacao/FUNCOES-DO-FONE.md)

### O que a investigação encontrou

- O fone usa o chip **JieLi JL710N** e o protocolo de ANC **V2.1.1**, por Bluetooth SPP.
- Os ganhos originais da unidade testada são **−18 dB** no cancelamento e **−6 dB** na transparência.
- O fone guarda dois filtros com uso: um de 7 seções, provavelmente do cancelamento, e outro de 5 seções, provavelmente da transparência.
- O canal de controle lê filtros e ganhos. Ele não dá acesso ao firmware, às vozes ou ao equalizador interno.

[Como a investigação foi feita](Documentacao/README.md)

### Como usar

Emparelhe o Mali 2 nas configurações Bluetooth do sistema antes de abrir o app. Os modos disponíveis são **Normal**, **Cancelamento de ruído (ANC)** e **Transparência**. Você pode consultar, ajustar e restaurar os ganhos de cancelamento e transparência nos dois lados. Nos apps nativos, **Lembrar ajustes** reaplica o modo confirmado e os ganhos salvos para o mesmo fone.

- **Windows:** bateria geral quando disponível, dados do fone, leitura de curvas ANC, exportação de dados ANC e controles de mídia e volume do computador.
- **Android:** bateria geral quando disponível, dados do fone, exportação de diagnóstico mediante confirmação e controles da mídia e do volume do celular. O aviso **Kuba Mali 2 conectado** aparece em segundo plano e pede permissão de notificações no Android 13 ou superior. Na beta, o perfil automático por aplicativo pede também acesso às notificações.
- **Web:** [conecte pelo navegador](https://soldieg.github.io/Kuba-audio/controles/) para mudar o modo, ler, ajustar e restaurar ganhos, identificar o perfil ANC e exportar diagnóstico. Use Chrome com Web Serial Bluetooth no computador ou no Android. Bateria, mídia, volume do sistema e reaplicação automática ficam nos apps nativos.

O **equalizador interno** segue em investigação. O **Modo Jogo** existe no fone e pode ser acionado pelo toque descrito no manual da Kuba. O controle do Modo Jogo pelo app ainda está em pesquisa. Linux e iOS estão no planejamento e ainda precisam de desenvolvimento e testes. Os controles de fone desta versão são para o Mali 2.

**Uso por sua conta e risco.** O mantenedor usou os controles no Windows e no Android com sua própria unidade e não observou problemas no uso normal. Ensaios de bancada com funções ainda desconhecidas apresentaram erros. Os resultados de uma única unidade não garantem compatibilidade com outras revisões. O projeto não se responsabiliza por erros ou danos ao dispositivo decorrentes do uso.

[Como foi feito e quais funções foram identificadas](Documentacao/README.md) · [Compilação e testes](Documentacao/COMPILACAO.md) · [Registros escritos anteriores](Legado/)

## English

**Kuba Audio** is an independent app for adjusting the **Kuba Mali 2**, a pair of true wireless Bluetooth earbuds made by Kuba Audio. This project is unaffiliated with the manufacturer. Development, research, and documentation used AI assistance, with human curation and testing.

| Platform | Version | Download |
| --- | --- | --- |
| Windows | 0.2.8 | [Executable (.exe)](https://github.com/soldieg/Kuba-audio/releases/download/android-v1.2.10/Kuba-Audio-Windows-0.2.8.exe) |
| Android 8 and later | 1.2.10 | [App (.apk)](https://github.com/soldieg/Kuba-audio/releases/download/android-v1.2.10/Kuba-Audio-Android-1.2.10.apk) |
| Windows, beta | 0.3.0 Beta 1 | [Executable (.exe)](https://github.com/soldieg/Kuba-audio/releases/download/kuba-audio-beta.3/Kuba-Audio-Windows-0.3.0-beta.1.exe) |
| Android, beta | 1.3.0 Beta 10 | [App (.apk)](https://github.com/soldieg/Kuba-audio/releases/download/kuba-audio-beta.3/Kuba-Audio-Android-1.3.0-beta.10.apk) |

### Beta status

| Status | Features |
| --- | --- |
| Confirmed on the earbuds in earlier versions | Normal, ANC, and Transparency, gain, curve reads, overall battery, media, and volume |
| New, still to be validated on the earbuds | 10, 15, or 31 band equalizer, per-side gain with five decimal places, profiles per app, Android widget and notification, Windows tray and shortcuts, full diagnostics |
| Experimental | Adaptive ANC, best gain search, room-based gain, microphone, curve editing, and hearing test |
| No known command | Internal equalizer, voice prompts, Game Mode, and per-earbud battery |

On Windows, the equalizer requires [Equalizer APO](https://sourceforge.net/projects/equalizerapo/), a free program. The equalizer runs on the computer or phone and stores nothing on the earbuds.

[What's new by platform](Documentacao/NOVIDADES.md#whats-new-and-feature-status) · [Known earbud functions, in Portuguese](Documentacao/FUNCOES-DO-FONE.md)

### What the investigation found

- The earbuds use the **JieLi JL710N** chip and ANC protocol **V2.1.1** over Bluetooth SPP.
- The test unit's original gains are **−18 dB** for cancellation and **−6 dB** for transparency.
- Two stored filters are in use: one with 7 sections, probably for cancellation, and one with 5 sections, probably for transparency.
- The control channel reads filters and gains. It gives no access to the firmware, voice prompts, or internal equalizer.

[How the investigation was done](Documentacao/README.en.md)

### How to use

Pair the earbuds in your system Bluetooth settings first. Switch among **Normal**, **Noise Cancellation (ANC)**, and **Transparency** modes. Read, adjust, and restore noise cancellation and transparency gain on both sides. In the native apps, **Remember settings** reapplies the last confirmed mode and saved gain values to the same headset.

- **Windows:** overall battery when available, device information, ANC curve reads and export, computer media controls and volume.
- **Android:** overall battery when available, device information, diagnostics export with confirmation, phone media controls and volume. A background connection banner requires permission to post notifications on Android 13 and later. In the beta, automatic profiles per app also require notification access.
- **Web:** [connect from the browser](https://soldieg.github.io/Kuba-audio/controles/?lang=en) to switch modes, read, change, and restore gains, identify the ANC profile, and export diagnostics. Use Chrome with Bluetooth Web Serial on desktop or Android. The native apps handle battery, system media and volume, and automatic settings restoration.

The **earbuds' equalizer** is still under investigation. The earbuds support **Game Mode** through the touch gesture in Kuba's manual. App control is still being researched. Linux and iOS are planned and require development and testing. The device controls in this release target the Mali 2.

**Use at your own risk.** The maintainer tested one unit on a phone and a Windows computer and observed no issues during normal use. Bench tests of functions still being investigated produced errors. Results may vary across hardware or firmware revisions. The project assumes no responsibility for device errors or damage resulting from use.

[Development and identified functions](Documentacao/README.en.md) · [Build and testing](Documentacao/COMPILACAO.en.md) · [Historical records](Legado/README-INDICE.md)
