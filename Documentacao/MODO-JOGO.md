# Modo Jogo do Kuba Mali 2

[Read in English](MODO-JOGO.en.md)

O manual descreve manter o sensor do fone esquerdo pressionado por três segundos. O aplicativo não inclui um botão de Modo Jogo porque os ensaios ainda não confirmaram um controle equivalente pelo Bluetooth.

## Revisão das capturas

As capturas do Windows com áudio contínuo foram comparadas antes e depois do toque. Nas sessões atribuídas à unidade pelo evento de conexão HCI, foram examinados o fluxo ACL, os canais L2CAP e a sinalização AVDTP. A revisão não encontrou `btavdtp.delay` na captura examinada. Uma sessão iniciada com o áudio já conectado também mostrou tráfego RTP, sem o início da negociação. As duas observações deixam a latência acústica da unidade em aberto.

O [script de inspeção offline](ferramentas/inspecionar_avdtp.py) permite repetir a leitura de sinalização AVDTP em uma captura PCAPNG ou BTSnoop já associada à unidade. Precisa de Python 3 e TShark no PATH. Se a captura tiver vários fones, use o identificador HCI observado na sessão da unidade.

```powershell
python Documentacao/ferramentas/inspecionar_avdtp.py captura.pcapng --handle 0x40
```

O resultado inclui o número e horário relativo do quadro, código do sinal, tipo de mensagem, codec e atraso quando presentes. O script lê um arquivo e não envia comandos ao fone.

## Medição acústica

1. Use um só host, mantenha a saída estéreo e o volume constantes e fixe a posição do fone perto do microfone.
2. Reproduza áudio contínuo e registre um pulso sonoro junto de um marcador visual gerado pela mesma fonte. Capture ambos no mesmo relógio de gravação.
3. Faça três rodadas, Modo Jogo desligado, ligado e desligado novamente. Troque o estado pelo sensor do fone e registre a confirmação sonora.
4. Compare pelo menos dez medições por estado. Separe o atraso contínuo da demora do primeiro som depois do silêncio.

O atraso AVDTP, quando presente, corresponde a um valor reportado pelo receptor. O experimento com o microfone mede o caminho completo na bancada. [Manual oficial](https://cdn.shopify.com/s/files/1/0792/7614/7003/files/manual-kuba-mali2.pdf?v=1768240454) · [Campos AVDTP no Wireshark](https://www.wireshark.org/docs/dfref/b/btavdtp.html) · [Especificação A2DP](https://www.bluetooth.com/wp-content/uploads/Files/Specification/HTML/a2dp_v1-4-1_1752513648/A2DP_v1.4.1/out/en/index-en.html)
