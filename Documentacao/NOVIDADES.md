# Novidades e estado das funções

[English](#whats-new-and-feature-status)

Beta 3 do Kuba Audio, com **Windows 0.3.0 Beta 1** e **Android 1.3.0 Beta 10**.

As versões novas passaram nos testes automáticos, com Bluetooth simulado. Elas ainda não foram validadas com o fone real. O uso detalhado está em [Funções do Kuba Audio](ESTUDIO-AUDIO.md).

## O que entrou nesta beta

| Função | Windows | Android |
| --- | --- | --- |
| Tela com ANC, Transparência, Equalização e Perfis | Sim | Sim |
| Equalizador de 10, 15 ou 31 bandas, por lado | Sim, com Equalizer APO | Sim, Android 9 ou superior |
| Desfazer, presets e JSON de equalização | Sim | Sim |
| Ganho com até cinco casas decimais e por lado | Sim | Sim |
| Sequência livre de modos | Sim | Sim |
| Perfil automático por aplicativo | Sim | Sim |
| Teste auditivo por tons | Sim | Sim |
| Diagnóstico completo e envio para o GitHub | Sim | Sim |
| Widget, painel na notificação e botão rápido | Não | Sim |
| Tocar em Conectado para desconectar | Não | Sim |
| Ícone perto do relógio e atalhos | Sim | Não |
| Encontrar qualquer Mali 2 pelo nome | Sim | Já existia |

## O que já foi confirmado no fone

Estas funções foram usadas pelo mantenedor em uma unidade, em versões anteriores:

- Normal, cancelamento de ruído (ANC) e transparência.
- Leitura, ajuste e restauração dos ganhos de ANC e transparência.
- Leitura da identidade do ANC e das curvas gravadas no fone.
- Bateria geral, quando o sistema informa.
- Controles de mídia e volume do computador ou celular.

## O que é novo e falta validar com o fone

- Equalizador e perfil automático.
- Ganho por lado. Falta confirmar no ouvido qual lado físico muda.
- Widget, notificação, botão rápido, bandeja e atalhos.
- Desconexão pelo aplicativo e diagnóstico completo.

## O que é experimental

- **ANC adaptativo por 60 segundos:** alterna Normal e ANC conforme o microfone. Pode reduzir a qualidade da música durante o teste.
- **Achar o melhor ganho:** percorre uma faixa de ganhos até você parar.
- **Ganho pelo ambiente, no Android:** usa a medição do microfone para ajustar o ganho.
- **Microfone:** compara sinais digitais. Não mede a pressão dentro do ouvido.
- **Curvas de ANC:** a edição é uma prévia. Nada é gravado no fone.
- **Teste auditivo:** sugere um ajuste. Não é exame médico.

## O que ainda não é possível

Não há comando conhecido para o equalizador interno, as vozes, o Modo Jogo, a ordem dos modos no toque ou a bateria de cada lado. Veja o [resumo da investigação](README.md) e [todas as funções conhecidas do fone](FUNCOES-DO-FONE.md).

---

# What's new and feature status

Kuba Audio Beta 3, with **Windows 0.3.0 Beta 1** and **Android 1.3.0 Beta 10**.

The new versions passed automated tests with simulated Bluetooth. They have not been validated with real earbuds yet.

## New in this beta

| Feature | Windows | Android |
| --- | --- | --- |
| ANC, Transparency, Equalizer, and Profiles tabs | Yes | Yes |
| 10, 15, or 31 band equalizer, per side | Yes, with Equalizer APO | Yes, Android 9 or later |
| Undo, presets, and equalizer JSON | Yes | Yes |
| Gain with up to five decimal places and per side | Yes | Yes |
| Custom mode sequence | Yes | Yes |
| Automatic profile per app | Yes | Yes |
| Tone hearing test | Yes | Yes |
| Full diagnostics and GitHub reports | Yes | Yes |
| Widget, notification panel, and quick tile | No | Yes |
| Tap Connected to disconnect | No | Yes |
| Tray icon and shortcuts | Yes | No |
| Find any Mali 2 by name | Yes | Already available |

## Confirmed on the earbuds

The maintainer used these on one unit in earlier versions:

- Normal, noise cancellation (ANC), and transparency.
- Reading, changing, and restoring ANC and transparency gain.
- Reading the ANC identity and the curves stored on the earbuds.
- Overall battery, when the system reports it.
- Computer or phone media and volume controls.

## New and still to be validated on the earbuds

- Equalizer and automatic profiles.
- Gain per side. Which physical side changes still needs a listening check.
- Widget, notification, quick tile, tray, and shortcuts.
- Disconnecting from the app and full diagnostics.

## Experimental

- **Adaptive ANC for 60 seconds:** switches between Normal and ANC based on the microphone. It may reduce music quality during the test.
- **Find the best gain:** steps through a gain range until you stop it.
- **Gain from the room, on Android:** uses the microphone reading to adjust gain.
- **Microphone:** compares digital signals. It does not measure pressure inside the ear.
- **ANC curves:** editing is a preview. Nothing is stored on the earbuds.
- **Hearing test:** suggests an adjustment. It is not a medical exam.

## Not possible yet

There is no known command for the internal equalizer, voice prompts, Game Mode, touch mode order, or per-earbud battery. See the [investigation summary](README.en.md).
