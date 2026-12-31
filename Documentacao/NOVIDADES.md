# Novidades e estado das funções

[English](#whats-new-and-feature-status)

Kuba Audio **1.4.0** para Windows e **1.4.1** para Android, com a versão web atualizada.

As versões passaram nos testes automáticos, com Bluetooth simulado. Elas ainda não foram validadas com o fone real. O uso detalhado está em [Funções do Kuba Audio](ESTUDIO-AUDIO.md).

## O que há em cada versão

| Função | Windows | Android | Web |
| --- | --- | --- | --- |
| Tela com ANC, Transparência, Equalização e Perfis | Sim | Sim | Não |
| Equalizador de 10, 15 ou 31 bandas, por lado | Sim, com Equalizer APO | Sim, Android 9 ou superior | Não |
| Desfazer, presets e JSON de equalização | Sim | Sim | Não |
| Ganho com até cinco casas decimais e por lado | Sim | Sim | Sim |
| Sequência livre de modos | Sim | Sim | Sim |
| Perfil automático por tipo de som | Sim | Sim | Não |
| Perfil automático por aplicativo | Sim | Não | Não |
| Teste auditivo por tons | Sim | Sim | Não |
| Diagnóstico completo e envio para o GitHub | Sim | Sim | Sim |
| Widget, painel na notificação e botão rápido | Não | Sim | Não |
| Tocar em Conectado para desconectar | Não | Sim | Não |
| Ícone perto do relógio e atalhos | Sim | Não | Não |
| Encontrar qualquer Mali 2 pelo nome | Sim | Já existia | Não |
| Perfis, histórico de ganhos e leitura das curvas de ANC | Sim | Sim | Sim |

## Android 1.4.1

O Google Play Protect bloqueou a instalação da 1.4.0 no Android. O Google bloqueia apps baixados fora da loja que declaram acesso às notificações, mesmo sem uso. O Kuba Audio declarava esse acesso só para saber qual aplicativo estava tocando.

- O acesso às notificações saiu do aplicativo, com o perfil automático por aplicativo.
- O perfil automático por tipo de som continua: chamada, jogo ou música e vídeo.
- O APK deixou de ser uma versão de depuração. A assinatura é a mesma, e a atualização mantém os dados.

A instalação sem o bloqueio ainda precisa ser confirmada em um celular. O Android pode mostrar o aviso comum de app desconhecido. Regras: [Google Play Protect](https://developers.google.com/android/play-protect/warning-dev-guidance).

## Correções da 1.4.0

A revisão do código das três versões encontrou estes erros, já corrigidos:

| Onde | O que acontecia | Agora |
| --- | --- | --- |
| Windows e Android | **Cancelar** a busca de ganho podia não devolver o valor anterior | Espera o fone ficar livre e devolve o ganho de cada lado |
| Windows e Android | Arrastar um controle do equalizador criava muitos passos de desfazer | Cada arraste é um passo |
| Windows | O equalizador de um perfil automático podia continuar ligado depois de fechar o app | Termina com o app. Só fica o equalizador que você ligou |
| Windows | O teste auditivo tocava através do equalizador | O equalizador fica fora do teste |
| Windows | O microfone e a busca de ganho continuavam ao trocar de aba | Param ao sair da aba |
| Windows | Mudar uma regra automática em uso não tinha efeito | Vale na hora |
| Windows | O resultado do diagnóstico podia se perder. O cabeçalho mostrava **Conectando…** em qualquer comando | Corrigidos |
| Windows | A pergunta de **Restaurar** aparecia fora da tela | A tela rola até ela |
| Android | **Conectar** no widget podia não fazer nada em versões recentes do sistema | Abre o app e conecta |
| Android | Negar o microfone deixava o ajuste pelo ambiente parado em **Ouvindo** | O teste termina e o ganho volta |
| Android | O app fechava e reabria o canal com o fone ao iniciar | Usa o canal que já está aberto |
| Web | Faltavam funções que os apps já tinham | Ver a tabela acima |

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
- As funções novas da versão web.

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

Kuba Audio **1.4.0** for Windows and **1.4.1** for Android, with the web version updated.

The new versions passed automated tests with simulated Bluetooth. They have not been validated with real earbuds yet.

## Features by version

| Feature | Windows | Android | Web |
| --- | --- | --- | --- |
| ANC, Transparency, Equalizer, and Profiles tabs | Yes | Yes | No |
| 10, 15, or 31 band equalizer, per side | Yes, with Equalizer APO | Yes, Android 9 or later | No |
| Undo, presets, and equalizer JSON | Yes | Yes | No |
| Gain with up to five decimal places and per side | Yes | Yes | Yes |
| Custom mode sequence | Yes | Yes | Yes |
| Automatic profile by kind of sound | Yes | Yes | No |
| Automatic profile per app | Yes | No | No |
| Tone hearing test | Yes | Yes | No |
| Full diagnostics and GitHub reports | Yes | Yes | Yes |
| Widget, notification panel, and quick tile | No | Yes | No |
| Tap Connected to disconnect | No | Yes | No |
| Tray icon and shortcuts | Yes | No | No |
| Find any Mali 2 by name | Yes | Already available | No |
| Profiles, gain history, and ANC curve reads | Yes | Yes | Yes |

## Android 1.4.1

Google Play Protect blocked the installation of 1.4.0 on Android. Google blocks apps downloaded outside the store that declare notification access, even when they do not use it. Kuba Audio declared it only to know which app was playing.

- Notification access is gone, together with the automatic profile per app.
- The automatic profile by kind of sound remains: call, game, or music and video.
- The APK is no longer a debug build. The signature is the same, and the update keeps your data.

Installation without the block still needs to be confirmed on a phone. Android may show its usual unknown app warning. Rules: [Google Play Protect](https://developers.google.com/android/play-protect/warning-dev-guidance).

## Fixes in 1.4.0

A code review of the three versions found these errors, now fixed:

| Where | What happened | Now |
| --- | --- | --- |
| Windows and Android | **Cancel** in the gain search could fail to restore the previous value | It waits until the earbuds are free and restores the gain of each side |
| Windows and Android | Dragging an equalizer control created many undo steps | Each drag is one step |
| Windows | The equalizer of an automatic profile could stay on after the app closed | It ends with the app. Only the equalizer you turned on remains |
| Windows | The hearing test played through the equalizer | The equalizer stays out of the test |
| Windows | The microphone and the gain search kept running in another tab | They stop when you leave the tab |
| Windows | Changing an automatic rule in use had no effect | It applies at once |
| Windows | The diagnostics result could be lost. The header showed **Connecting…** for any command | Fixed |
| Windows | The **Restore** question appeared off screen | The screen scrolls to it |
| Android | **Connect** in the widget could do nothing on recent system versions | It opens the app and connects |
| Android | Refusing the microphone left room-based gain stuck on **Listening** | The test ends and the gain returns |
| Android | The app closed and reopened the channel to the earbuds on start | It uses the channel that is already open |
| Web | Features that the apps already had were missing | See the table above |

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
- The new web features.

## Experimental

- **Adaptive ANC for 60 seconds:** switches between Normal and ANC based on the microphone. It may reduce music quality during the test.
- **Find the best gain:** steps through a gain range until you stop it.
- **Gain from the room, on Android:** uses the microphone reading to adjust gain.
- **Microphone:** compares digital signals. It does not measure pressure inside the ear.
- **ANC curves:** editing is a preview. Nothing is stored on the earbuds.
- **Hearing test:** suggests an adjustment. It is not a medical exam.

## Not possible yet

There is no known command for the internal equalizer, voice prompts, Game Mode, touch mode order, or per-earbud battery. See the [investigation summary](README.en.md).
