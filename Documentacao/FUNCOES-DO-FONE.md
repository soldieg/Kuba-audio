# Todas as funções conhecidas do Kuba Mali 2

Este documento reúne o que o Mali 2 respondeu na bancada e o que o SDK público do chip chama de cada item. São duas fontes diferentes:

- **Observado no fone:** resposta validada por CRC em uma única unidade, entre 10 e 30/12/2026.
- **Nome no SDK:** nome e finalidade em um projeto público de referência para o mesmo chip. Ajuda a entender a resposta, mas não prova o que a fabricante compilou no Mali 2.

Nenhum código do SDK é publicado aqui.

> **Aviso:** os comandos marcados com **Não enviar** gravam dados, iniciam treinos ou já derrubaram a conexão. O aplicativo não usa esses comandos. Não há método de recuperação confirmado para este fone.

## Identificação

| Item | Valor observado |
| --- | --- |
| Chip | JieLi JL710N, versão `0x07` |
| Protocolo de ANC | `V2.1.1` |
| Estrutura | Feed-forward (FF), microfone externo |
| Canal informado | `0x01` |
| Ordem máxima dos filtros | 10 |
| Transporte | Bluetooth SPP, RFCOMM |

## Formato do quadro

```
AA 55 | seq | 00 | tamanho (2 bytes, LE) | comando + dados | CRC (2 bytes, LE)
```

- `seq` começa em 1 e nunca é 0.
- O tamanho inclui o byte do comando.
- O CRC é o CRC-16/XMODEM, com polinômio `0x1021` e início `0x0000`, calculado desde `AA 55`.
- Resposta igual ao comando, sem dados, significa que o comando foi aceito. Isso não prova qual função ele executou.
- `FE xx` é recusa. `FF` é comando desconhecido.

| Recusa | Significado |
| --- | --- |
| `00` | Sem erro |
| `01` | Fone fora de linha |
| `02` | O fone devolveu falha |
| `03` | Treino em andamento |
| `04` | Sem filtros de treino |
| `05` | Tamanho inválido na gravação de filtros |
| `06` | Tamanho de parâmetro inválido |
| `07` | Versão incompatível |
| `08` | Falha ao ler arquivo |
| `09` | Falha ao gravar arquivo |
| `0A` | Ferramenta não associada (observado, fora da tabela de referência) |

## Comandos

| Código | Nome no SDK | O que faz | No Mali 2 | No aplicativo |
| --- | --- | --- | --- | --- |
| `0x04` | `CMD_GET_VERSION` | Versão ANC | Consulta confirmada | Usado |
| `0x13` | `CMD_ANC_OFF` | Modo normal | Modo confirmado | Usado |
| `0x14` | `CMD_ANC_ON` | Cancelamento | Modo confirmado | Usado |
| `0x15` | `CMD_ANC_PASS` | Transparência | Modo confirmado | Usado |
| `0x20` | `CMD_READ_START` | Iniciar leitura clássica | Respondeu 496 bytes | Não |
| `0x21` | `CMD_READ_DATA` | Ler trecho clássico | Recusado sem associação da ferramenta | Não |
| `0x22` | `CMD_WRITE_START` | Iniciar gravação clássica | Não testado | **Não enviar** |
| `0x23` | `CMD_WRITE_DATA` | Transferir dados clássicos | Enviado incompleto, derrubou a conexão | **Não enviar** |
| `0x24` | `CMD_WRITE_END` | Finalizar gravação clássica | Enviado incompleto, derrubou a conexão | **Não enviar** |
| `0x29` | `CMD_SET_ID` | Atualizar parâmetro | FF e transparência confirmados | Usado |
| `0x2A` | `CMD_GET_ID` | Consultar parâmetro | Consulta confirmada | Usado |
| `0x2B` | `CMD_TOOLS_SET_GAIN` | Atualizar conjunto de ganhos | Não testado | **Não enviar** |
| `0x2C` | `CMD_TOOLS_GET_GAIN` | Ler conjunto de ganhos | Consulta confirmada | Usado |
| `0x2D` | `CMD_ANC_BYPASS` | Desviar processamento | Não testado | **Não enviar** |
| `0x2E` | `CMD_GET_ANC_MODE` | Consultar estrutura de treinamento | Consulta confirmada | Usado |
| `0x2F` | `CMD_SET_ANC_MODE` | Selecionar estrutura de treinamento | Não testado | **Não enviar** |
| `0x30` | `CMD_GET_COEFF_SIZE` | Tamanho do banco de filtros | Consulta confirmada | Usado |
| `0x31` | — | Iniciar treino com microfone mudo | Não enviado | **Não enviar** |
| `0x32` | — | Aviso de fim do treino | Evento do fone | Não |
| `0x33` | — | Ler informações do treino | Não enviado | Não |
| `0x34` | `CMD_READ_FILE_START` | Iniciar leitura de arquivo | Consulta confirmada | Usado |
| `0x35` | `CMD_READ_FILE_DATA` | Ler trecho de arquivo | Consulta confirmada | Usado |
| `0x36` | `CMD_WRITE_FILE_START` | Iniciar gravação de arquivo | Não testado | **Não enviar** |
| `0x37` | `CMD_WRITE_FILE_DATA` | Transferir trecho para gravação | Não testado | **Não enviar** |
| `0x38` | `CMD_WRITE_FILE_END` | Finalizar gravação de arquivo | Não testado | **Não enviar** |
| `0x39` | `CMD_GET_CHIP_VERSION` | Família do chip | Consulta confirmada | Usado |
| `0x3A` | — | Iniciar treino de transparência | Não enviado | **Não enviar** |
| `0x3B` | — | Aviso de fim do treino de transparência | Evento do fone | Não |
| `0x3C` | `CMD_TRIGER_CREATE_SPK_MIC` | Gerar dados de alto-falante e microfone | Respondeu e o operador ouviu chiado | **Não enviar** |
| `0x3D` | `CMD_CREATE_SPK_MIC_END` | Encerrar geração de dados | Não testado | Não |
| `0x3E` | `CMD_GET_ANC_CH` | Canal ANC | Consulta confirmada | Usado |
| `0x3F` | `CMD_PAIR_KEY` | Associação da ferramenta | Caminho de leitura usado | Usado |
| `0x40` | `CMD_PAIR_SUCC` | Estado da associação da ferramenta | Não testado | Não |
| `0x41` | `CMD_MIC_DATA_EXPORT_EN` | Ativar coleta de microfone | Respondeu. Em Normal, valores parados. Em ANC e Transparência, zero | Não |
| `0x42` | `CMD_MIC_DATA_SEND` | Dados do microfone | Devolve 2 bytes. Significado não comprovado | Não |
| `0x43` | `CMD_GET_ANC_MAX_ORDER` | Ordem máxima | Consulta confirmada | Usado |
| `0x47` | `CMD_ANC_ADAPTIVE_MODE` | Modo adaptativo | Não testado | Não |
| `0x48` | `CMD_ANC_IIR_SEL` | Selecionar IIR adaptativo | Não testado | Não |
| `0x49` | `CMD_EAR_ROLE_SWITCH` | Alternar papel TWS | Respondeu ao código. Função não testada | Não |
| `0x4A` | `CMD_DEVELOP_MODE_SET` | Modo de desenvolvimento | Respondeu ao código. Função não testada | Não |
| `0x55` | `CMD_MUTL_SCENE_SET` | Selecionar cena | Sem suporte observado | Não |
| `0x5B` | `CMD_DEBUG_TOOL_OPEN` | Abrir diagnóstico | Só confirmação, sem dados | Não |
| `0x5C` | `CMD_DEBUG_TOOL_CLOSE` | Fechar diagnóstico | Só confirmação, sem dados | Não |
| `0x5D` | `CMD_PRODUCTION_MODE_SET` | Modo de produção | Não testado | Não |
| `0x5F` | `CMD_MIC_CMP_GAIN_EN` | Ativar calibração de microfone | Não testado | Não |
| `0x60` | `CMD_MIC_CMP_GAIN_SET` | Definir calibração | Não testado | Não |
| `0x61` | `CMD_MIC_CMP_GAIN_GET` | Consultar calibração | Não testado | Não |
| `0x62` | `CMD_MIC_CMP_GAIN_CLEAN` | Limpar calibração | Não testado | Não |
| `0x63` | `CMD_MIC_CMP_GAIN_SAVE` | Salvar calibração | Não testado | Não |
| `0xB0` | `CMD_ANC_EXT_TOOL` | Extensão ANC | Não testado | Não |
| `0xB1` | `CMD_DEBUG_USER_CMD` | Diagnóstico personalizado | Não testado | Não |
| `0xFD` | `CMD_PASSTHROUGH` | Encaminhar subcomando | Respondeu ao código. Não enviar sem parâmetros | Não |
| `0xFE` | `CMD_FAIL` | Resposta de falha | Resposta de protocolo | Não |
| `0xFF` | `CMD_UNDEFINE` | Resposta de comando desconhecido | Resposta de protocolo | Não |

### Detalhes que importam

- **Modos:** `0x13` Normal, `0x14` Cancelamento e `0x15` Transparência. A troca por esses comandos não toca voz. O fone não informa o modo atual quando ele muda pelo toque.
- **Ganhos:** `0x29` muda um ganho e `0x2A` o lê. O aplicativo sempre relê o valor depois de mudar.
- **Arquivos:** `0x34` escolhe e `0x35` lê em blocos de até 200 bytes. A leitura exige a associação `0x3F`.

## Parâmetros de `0x29` e `0x2A`

O valor é um número linear de 32 bits. A conversão é `dB = 20 × log10(valor)`. A escala linear permite mais casas do que o ouvido percebe. O aplicativo aceita cinco casas decimais em dB.

| Ajuste | Esquerdo | Direito | Original | Limite no aplicativo |
| --- | --- | --- | --- | --- |
| Cancelamento (FF) | `0x14` | `0x58` | −18 dB | −30 a +3 dB |
| Realimentação (FB) | `0x1F` | `0x59` | 0 dB | Só leitura |
| Transparência | `0x44` | `0x5A` | −6 dB | −30 a 0 dB |
| Compensação da música (CMP) | `0x57` | `0x5B` | 0 dB | Só leitura |

Os nomes esquerdo e direito vêm do SDK. Falta confirmar no ouvido qual lado físico muda.

Lista completa dos parâmetros com nome. Os demais códigos de `0x00` a `0xFF` foram recusados e não têm nome:

| Código | Nome no SDK | Finalidade | Leitura no fone | Gravação no fone |
| --- | --- | --- | --- | --- |
| `0x11` | `ANC_REF_MIC_GAIN_SET` | Microfones de ANC | Recusado | Sem validação |
| `0x12` | `ANC_ERR_MIC_GAIN_SET` | Microfones de ANC | Recusado | Sem validação |
| `0x13` | `ANC_DAC_GAIN_SET` | Ganho do conversor de saída | Recusado | Sem validação |
| `0x14` | `ANC_FFGAIN_SET` | Ganho FF externo | Lido | Releitura e restauração |
| `0x1F` | `ANC_FBGAIN_SET` | Realimentação FB | Lido | Sem validação |
| `0x40` | `ANC_SAMPLE_RATE_SET` | Taxa ou ordem dos filtros | Recusado | Sem validação |
| `0x41` | `ANC_ORDER_SET` | Taxa ou ordem dos filtros | Recusado | Sem validação |
| `0x42` | `ANC_TRANS_HPF_SET` | Passa-altas da transparência | Recusado | Sem validação |
| `0x43` | `ANC_TRANS_LPF_SET` | Passa-baixas da transparência | Recusado | Sem validação |
| `0x44` | `ANC_TRANS_GAIN_SET` | Ganho da transparência | Lido | Releitura e restauração |
| `0x45` | `ANC_TRANS_SAMPLE_RATE_SET` | Taxa ou ordem dos filtros | Recusado | Sem validação |
| `0x46` | `ANC_TRANS_ORDER_SET` | Taxa ou ordem dos filtros | Recusado | Sem validação |
| `0x51` | `ANC_CMP_EN_SET` | Habilitação CMP | Recusado | Sem validação |
| `0x52` | `ANC_DRC_EN_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x53` | `ANC_AHS_EN_SET` | Supressão de apito | Recusado | Sem validação |
| `0x54` | `ANC_DCC_SEL_SET` | Controle DCC | Recusado | Sem validação |
| `0x55` | `ANC_GAIN_SIGN_SET` | Polaridade | Recusado | Sem validação |
| `0x56` | `ANC_NOISE_LVL_SET` | Ruído de treinamento | Recusado | Sem validação |
| `0x57` | `ANC_CMP_GAIN_SET` | Compensação musical CMP | Lido | Sem validação |
| `0x58` | `ANC_RFF_GAIN_SET` | Ganho FF externo | Lido | Releitura e restauração |
| `0x59` | `ANC_RFB_GAIN_SET` | Realimentação FB | Lido | Sem validação |
| `0x5A` | `ANC_RTRANS_GAIN_SET` | Ganho da transparência | Lido | Releitura e restauração |
| `0x5B` | `ANC_RCMP_GAIN_SET` | Compensação musical CMP | Lido | Sem validação |
| `0x5C` | `ANC_DRCFF_ZERO_DET_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x5D` | `ANC_DRCFF_DAT_MODE_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x5E` | `ANC_DRCFF_LPF_SEL_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x5F` | `ANC_DRCFB_ZERO_DET_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x60` | `ANC_DRCFB_DAT_MODE_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x61` | `ANC_DRCFB_LPF_SEL_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x62` | `ANC_DRCFF_LTHR_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x63` | `ANC_DRCFF_HTHR_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x64` | `ANC_DRCFF_LGAIN_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x65` | `ANC_DRCFF_HGAIN_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x66` | `ANC_DRCFF_NORGAIN_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x67` | `ANC_DRCFB_LTHR_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x68` | `ANC_DRCFB_HTHR_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x69` | `ANC_DRCFB_LGAIN_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x6A` | `ANC_DRCFB_HGAIN_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x6B` | `ANC_DRCFB_NORGAIN_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x6C` | `ANC_DRCTRANS_LTHR_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x6D` | `ANC_DRCTRANS_HTHR_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x6E` | `ANC_DRCTRANS_LGAIN_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x6F` | `ANC_DRCTRANS_HGAIN_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x70` | `ANC_DRCTRANS_NORGAIN_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x71` | `ANC_AHS_DLY_SET` | Supressão de apito | Recusado | Sem validação |
| `0x72` | `ANC_AHS_TAP_SET` | Supressão de apito | Recusado | Sem validação |
| `0x73` | `ANC_AHS_WN_SHIFT_SET` | Supressão de apito | Recusado | Sem validação |
| `0x74` | `ANC_AHS_WN_SUB_SET` | Supressão de apito | Recusado | Sem validação |
| `0x75` | `ANC_AHS_SHIFT_SET` | Supressão de apito | Recusado | Sem validação |
| `0x76` | `ANC_AHS_U_SET` | Supressão de apito | Recusado | Sem validação |
| `0x77` | `ANC_AHS_GAIN_SET` | Supressão de apito | Recusado | Sem validação |
| `0x78` | `ANC_FADE_STEP_SET` | Transição de ganho | Recusado | Sem validação |
| `0x79` | `ANC_AUDIO_DRC_THR_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x7A` | `ANC_AHS_NLMS_SEL_SET` | Supressão de apito | Recusado | Sem validação |
| `0x7B` | `ANC_R_FFMIC_GAIN_SET` | Microfones de ANC | Recusado | Sem validação |
| `0x7C` | `ANC_R_FBMIC_GAIN_SET` | Microfones de ANC | Recusado | Sem validação |
| `0x7D` | `ANC_FB_1ST_DCC_SET` | Controle DCC | Recusado | Sem validação |
| `0x7E` | `ANC_FF_2ND_DCC_SET` | Controle DCC | Recusado | Sem validação |
| `0x7F` | `ANC_FB_2ND_DCC_SET` | Controle DCC | Recusado | Sem validação |
| `0x80` | `ANC_DRC_FF_2DCC_SET` | Controle DCC | Recusado | Sem validação |
| `0x81` | `ANC_DRC_FB_2DCC_SET` | Controle DCC | Recusado | Sem validação |
| `0x82` | `ANC_DRC_DCC_DET_TIME_SET` | Controle DCC | Recusado | Sem validação |
| `0x83` | `ANC_DRC_DCC_RES_TIME_SET` | Controle DCC | Recusado | Sem validação |
| `0x8B` | `ANC_ADAPTIVE_REF_FB_FRE` | Referência adaptativa FB | Recusado | Sem validação |
| `0x8C` | `ANC_ADAPTIVE_REF_FB_G` | Referência adaptativa FB | Recusado | Sem validação |
| `0x8D` | `ANC_ADAPTIVE_REF_FB_Q` | Referência adaptativa FB | Recusado | Sem validação |
| `0x8E` | `ANC_ADAPTIVE_REF_EN` | Referência adaptativa FB | Recusado | Sem validação |
| `0x97` | `ANC_DRC_TOP_FF_STR_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x98` | `ANC_DRC_TOP_FB_STR_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x99` | `ANC_DRC_TOP_TRANS_STR_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x9A` | `ANC_DRC_CORE_FF_STR_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x9B` | `ANC_DRC_CORE_FB_STR_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x9C` | `ANC_DRC_CORE_TRANS_STR_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x9D` | `ANC_DRC_DAC_MUX_STR_SET` | Controle de dinâmica | Recusado | Sem validação |
| `0x9E` | `ANC_ADAPTIVE_DCC_MODE` | Controle DCC | Recusado | Sem validação |
| `0x9F` | `ANC_ADAPTIVE_DCC_STR_FF` | Controle DCC | Recusado | Sem validação |
| `0xA0` | `ANC_ADAPTIVE_DCC_STR_FB` | Controle DCC | Recusado | Sem validação |
| `0xA1` | `ANC_L_FFMIC_CMP_GAIN_SET` | Calibração dos microfones de ANC | Lido | Sem validação |
| `0xA2` | `ANC_L_FBMIC_CMP_GAIN_SET` | Calibração dos microfones de ANC | Lido | Sem validação |
| `0xA3` | `ANC_R_FFMIC_CMP_GAIN_SET` | Calibração dos microfones de ANC | Lido | Sem validação |
| `0xA4` | `ANC_R_FBMIC_CMP_GAIN_SET` | Calibração dos microfones de ANC | Lido | Sem validação |
| `0xA5` | `ANC_MIC_CMP_GAIN_EN_SET` | Calibração dos microfones de ANC | Recusado | Sem validação |

## Arquivos do fone

| Código | Conteúdo | Tamanho |
| --- | --- | --- |
| 0 | Filtros de ANC e transparência | 496 bytes |
| 2 | Ganhos e opções | 236 bytes |
| 8 | Igual ao arquivo 0 | 496 bytes |
| 1 | Recusado | — |
| 3 a 7 e 9 a 15 | Vazios | 0 |

O canal não dá acesso ao firmware.

### Filtros (496 bytes)

Cada seção é um filtro biquad com cinco números de 64 bits: `b0`, `b1`, `b2`, `a1` e `a2`.

| Filtro | Uso provável | Seções |
| --- | --- | --- |
| 0 | Cancelamento (FF) | 7 |
| 3 | Transparência | 5 |

A frequência em Hz depende da taxa interna do processador, que ainda não foi confirmada. Por isso o aplicativo mostra a posição como fração dessa taxa.

### Ganhos e opções (236 bytes)

Valores originais da unidade testada. Os nomes vêm do SDK. Os bytes 204 a 235 não têm nome conhecido.

| Byte | Campo | Tipo | Valor | Grupo |
| --- | --- | --- | --- | --- |
| 0 | `version` | u16 | 28928 | Versão e entrada |
| 2 | `dac_gain` | u8 | 3 | Versão e entrada |
| 3 | `l_ffmic_gain` | u8 | 4 | Versão e entrada |
| 4 | `l_fbmic_gain` | u8 | 2 | Versão e entrada |
| 5 | `r_ffmic_gain` | u8 | 2 | Versão e entrada |
| 6 | `r_fbmic_gain` | u8 | 2 | Versão e entrada |
| 7 | `cmp_en` | u8 | 1 | Opções de processamento |
| 8 | `drc_en` | u8 | 0 | Opções de processamento |
| 9 | `ahs_en` | u8 | 0 | Opções de processamento |
| 10 | `gain_sign` | u8 | 17 | Opções de processamento |
| 11 | `noise_lvl` | u8 | 0 | Opções de processamento |
| 12 | `ff_alogm` | u8 | 5 | Opções de processamento |
| 13 | `fb_alogm` | u8 | 5 | Opções de processamento |
| 14 | `cmp_alogm` | u8 | 5 | Opções de processamento |
| 15 | `trans_alogm` | u8 | 5 | Opções de processamento |
| 16 | `l_ffgain` | float | 0.125892535 | Ganhos lineares |
| 20 | `l_fbgain` | float | 1 | Ganhos lineares |
| 24 | `l_transgain` | float | 0.501187205 | Ganhos lineares |
| 28 | `l_cmpgain` | float | 1 | Ganhos lineares |
| 32 | `r_ffgain` | float | 0.125892535 | Ganhos lineares |
| 36 | `r_fbgain` | float | 1 | Ganhos lineares |
| 40 | `r_transgain` | float | 0.501187205 | Ganhos lineares |
| 44 | `r_cmpgain` | float | 1 | Ganhos lineares |
| 48 | `drc_top_ff.threshold` | u16 | 531 | Dinâmica |
| 50 | `drc_top_ff.ratio` | u8 | 255 | Dinâmica |
| 51 | `drc_top_ff.mkg` | u8 | 0 | Dinâmica |
| 52 | `drc_top_ff.knee` | u8 | 0 | Dinâmica |
| 53 | `drc_top_ff.att_time` | u8 | 3 | Dinâmica |
| 54 | `drc_top_ff.rls_time` | u8 | 13 | Dinâmica |
| 55 | `drc_top_ff.bypass` | u8 | 1 | Dinâmica |
| 56 | `drc_top_fb.threshold` | u16 | 531 | Dinâmica |
| 58 | `drc_top_fb.ratio` | u8 | 255 | Dinâmica |
| 59 | `drc_top_fb.mkg` | u8 | 0 | Dinâmica |
| 60 | `drc_top_fb.knee` | u8 | 0 | Dinâmica |
| 61 | `drc_top_fb.att_time` | u8 | 3 | Dinâmica |
| 62 | `drc_top_fb.rls_time` | u8 | 13 | Dinâmica |
| 63 | `drc_top_fb.bypass` | u8 | 1 | Dinâmica |
| 64 | `drc_top_trans.threshold` | u16 | 531 | Dinâmica |
| 66 | `drc_top_trans.ratio` | u8 | 255 | Dinâmica |
| 67 | `drc_top_trans.mkg` | u8 | 0 | Dinâmica |
| 68 | `drc_top_trans.knee` | u8 | 0 | Dinâmica |
| 69 | `drc_top_trans.att_time` | u8 | 3 | Dinâmica |
| 70 | `drc_top_trans.rls_time` | u8 | 13 | Dinâmica |
| 71 | `drc_top_trans.bypass` | u8 | 1 | Dinâmica |
| 72 | `drc_core_ff.threshold` | u16 | 531 | Dinâmica |
| 74 | `drc_core_ff.ratio` | u8 | 255 | Dinâmica |
| 75 | `drc_core_ff.mkg` | u8 | 0 | Dinâmica |
| 76 | `drc_core_ff.knee` | u8 | 0 | Dinâmica |
| 77 | `drc_core_ff.att_time` | u8 | 3 | Dinâmica |
| 78 | `drc_core_ff.rls_time` | u8 | 13 | Dinâmica |
| 79 | `drc_core_ff.bypass` | u8 | 1 | Dinâmica |
| 80 | `drc_core_fb.threshold` | u16 | 531 | Dinâmica |
| 82 | `drc_core_fb.ratio` | u8 | 255 | Dinâmica |
| 83 | `drc_core_fb.mkg` | u8 | 0 | Dinâmica |
| 84 | `drc_core_fb.knee` | u8 | 0 | Dinâmica |
| 85 | `drc_core_fb.att_time` | u8 | 3 | Dinâmica |
| 86 | `drc_core_fb.rls_time` | u8 | 13 | Dinâmica |
| 87 | `drc_core_fb.bypass` | u8 | 1 | Dinâmica |
| 88 | `drc_core_trans.threshold` | u16 | 531 | Dinâmica |
| 90 | `drc_core_trans.ratio` | u8 | 255 | Dinâmica |
| 91 | `drc_core_trans.mkg` | u8 | 0 | Dinâmica |
| 92 | `drc_core_trans.knee` | u8 | 0 | Dinâmica |
| 93 | `drc_core_trans.att_time` | u8 | 3 | Dinâmica |
| 94 | `drc_core_trans.rls_time` | u8 | 13 | Dinâmica |
| 95 | `drc_core_trans.bypass` | u8 | 1 | Dinâmica |
| 96 | `drc_dac_mux.threshold` | u16 | 531 | Dinâmica |
| 98 | `drc_dac_mux.ratio` | u8 | 255 | Dinâmica |
| 99 | `drc_dac_mux.mkg` | u8 | 0 | Dinâmica |
| 100 | `drc_dac_mux.knee` | u8 | 0 | Dinâmica |
| 101 | `drc_dac_mux.att_time` | u8 | 3 | Dinâmica |
| 102 | `drc_dac_mux.rls_time` | u8 | 13 | Dinâmica |
| 103 | `drc_dac_mux.bypass` | u8 | 1 | Dinâmica |
| 104 | `dcc_ff.norm_dc_par` | u8 | 0 | Controle DCC |
| 105 | `dcc_ff.pwr_dc_par` | u8 | 2 | Controle DCC |
| 106 | `dcc_ff.amp1_dc_par` | u8 | 0 | Controle DCC |
| 107 | `dcc_ff.amp2_dc_par` | u8 | 6 | Controle DCC |
| 108 | `dcc_ff.pwr_thr` | u16 | 12000 | Controle DCC |
| 110 | `dcc_ff.amp_thr` | u16 | 12000 | Controle DCC |
| 112 | `dcc_ff.adj_dc_par1` | u8 | 0 | Controle DCC |
| 113 | `dcc_ff.adj_dc_par2` | u8 | 6 | Controle DCC |
| 114 | `dcc_ff.adj_incr_step` | u8 | 0 | Controle DCC |
| 115 | `dcc_ff.adj_upd_sample` | u8 | 0 | Controle DCC |
| 116 | `dcc_fb.norm_dc_par` | u8 | 0 | Controle DCC |
| 117 | `dcc_fb.pwr_dc_par` | u8 | 2 | Controle DCC |
| 118 | `dcc_fb.amp1_dc_par` | u8 | 0 | Controle DCC |
| 119 | `dcc_fb.amp2_dc_par` | u8 | 6 | Controle DCC |
| 120 | `dcc_fb.pwr_thr` | u16 | 12000 | Controle DCC |
| 122 | `dcc_fb.amp_thr` | u16 | 12000 | Controle DCC |
| 124 | `dcc_fb.adj_dc_par1` | u8 | 0 | Controle DCC |
| 125 | `dcc_fb.adj_dc_par2` | u8 | 6 | Controle DCC |
| 126 | `dcc_fb.adj_incr_step` | u8 | 0 | Controle DCC |
| 127 | `dcc_fb.adj_upd_sample` | u8 | 0 | Controle DCC |
| 128 | `ahs_dly` | u8 | 1 | Controle de apito e parâmetros gerais |
| 129 | `ahs_tap` | u8 | 59 | Controle de apito e parâmetros gerais |
| 130 | `ahs_wn_shift` | u8 | 9 | Controle de apito e parâmetros gerais |
| 131 | `ahs_wn_sub` | u8 | 1 | Controle de apito e parâmetros gerais |
| 132 | `ahs_shift` | u16 | 210 | Controle de apito e parâmetros gerais |
| 134 | `ahs_u` | u16 | 4000 | Controle de apito e parâmetros gerais |
| 136 | `ahs_gain` | s16 | -1024 | Controle de apito e parâmetros gerais |
| 138 | `ahs_nlms_sel` | u8 | 0 | Controle de apito e parâmetros gerais |
| 139 | `developer_mode` | u8 | 0 | Controle de apito e parâmetros gerais |
| 140 | `audio_drc_thr` | float | -6 | Controle de apito e parâmetros gerais |
| 144 | `dcc_mode` | u8 | 0 | Controle de apito e parâmetros gerais |
| 145 | `adaptive_ref_en` | u8 | 0 | Referência adaptativa |
| 146 | `mic_cmp_gain_en` | u8 | 0 | Referência adaptativa |
| 147 | `reserve_1` | u8 | 0 | Referência adaptativa |
| 148 | `adaptive_ref_fb_f` | float | 120 | Referência adaptativa |
| 152 | `adaptive_ref_fb_g` | float | 15 | Referência adaptativa |
| 156 | `adaptive_ref_fb_q` | float | 0.400000006 | Referência adaptativa |
| 160 | `l_ffmic_cmp_gain` | float | 0 | Calibração ANC |
| 164 | `l_fbmic_cmp_gain` | float | 0 | Calibração ANC |
| 168 | `r_ffmic_cmp_gain` | float | 0 | Calibração ANC |
| 172 | `r_fbmic_cmp_gain` | float | 0 | Calibração ANC |
| 176 | `hd_en` | u8 | 0 | Detecção de apito |
| 177 | `hd_corr_thr` | u8 | 0 | Detecção de apito |
| 178 | `hd_corr_gain` | u16 | 0 | Detecção de apito |
| 180 | `hd_corr_dly` | u8 | 0 | Detecção de apito |
| 181 | `hd_pwr_rate` | u8 | 0 | Detecção de apito |
| 182 | `hd_pwr_ctl_gain_en` | u8 | 0 | Detecção de apito |
| 183 | `hd_pwr_ctl_ahsrst_en` | u8 | 0 | Detecção de apito |
| 184 | `hd_pwr_thr` | u16 | 0 | Detecção de apito |
| 186 | `hd_pwr_ctl_gain` | u16 | 0 | Detecção de apito |
| 188 | `hd_pwr_ref_ctl_en` | u8 | 0 | Detecção de apito |
| 189 | `hd_pwr_err_ctl_en` | u8 | 0 | Detecção de apito |
| 190 | `hd_pwr_ref_ctl_hthr` | u16 | 0 | Detecção de apito |
| 192 | `hd_pwr_ref_ctl_lthr1` | u16 | 0 | Detecção de apito |
| 194 | `hd_pwr_ref_ctl_lthr2` | u16 | 0 | Detecção de apito |
| 196 | `hd_pwr_err_ctl_hthr` | u16 | 0 | Detecção de apito |
| 198 | `hd_pwr_err_ctl_lthr1` | u16 | 0 | Detecção de apito |
| 200 | `hd_pwr_err_ctl_lthr2` | u16 | 0 | Detecção de apito |
| 202 | `reserve_2` | u8 | 0 | Reserva |
| 203 | `reserve_3` | u8 | 0 | Reserva |

## O que este canal não faz

| Pedido | Situação |
| --- | --- |
| Equalizador de música dentro do fone | Nenhum comando conhecido. O equalizador do aplicativo age no celular ou no computador |
| Trocar ou desligar as vozes | Nenhum comando conhecido. O arquivo de voz e o volume ficam no firmware |
| Mudar a ordem dos modos no toque do fone | Nenhum comando conhecido. A sequência do aplicativo vale para o aplicativo, o widget e a bandeja |
| Modo Jogo | Sem leitura nem comando confirmado |
| Bateria de cada lado e do estojo | O sistema informa apenas um valor geral |
| Saber o modo após um toque no fone | O fone não avisa |

O protocolo de configuração do mesmo fabricante de chips, o RCSP, não respondeu nas condições testadas. A causa não foi identificada.

## Funções da biblioteca de ANC do SDK

São os nomes das funções presentes na biblioteca pública de referência. Servem como mapa de estudo. Não foram lidas no Mali 2, e o aplicativo não as chama.

### anc

Liga o ANC, abre microfones e saída, aplica ganhos e filtros. 82 funções:

`audio_anc_param_init`, `audio_anc_coeff_check`, `audio_anc_run`, `audio_anc_permit`, `anc_sample_rate_param_ctl`, `anc_process`, `audio_anc_close`, `audio_anc_train`, `audio_anc_hw_close`, `audio_anc_en_set`, `audio_anc_norgain`, `anc_fade_ctr_ch_check`, `audio_anc_fade_cfg_set`, `audio_anc_fade`, `anc_coeff_online_update`, `audio_anc_cmp_en`, `audio_anc_gain_sign`, `audio_anc_drc_ctrl`, `anc_spp_debug_process`, `audio_anc_fade_dly_get`, `anc_dma_on`, `anc_dma_stop`, `anc_spp_mic_data_get`, `anc_dma_ie`, `audio_anc_debug_data_output`, `audio_anc_reset`, `anc_api_set_fade_en`, `anc_isr`, `anc_coeff_single_fill`, `audio_anc_gains_version_verify`, `audio_anc_max_yorder_verify`, `audio_anc_param_normalize`, `anc_cfg_test`, `anc_cfg_single_param_len_check`, `anc_cfg_single_param_update`, `anc_cfg_single_param_read`, `anc_api_set_callback`, `anc_api_get_fade_en`, `anc_api_get_train_param`, `anc_api_get_train_step`, `anc_api_set_trans_aim_pow`, `anc_online_busy_set`, `anc_online_busy_get`, `anc_debug_ctr`, `anc_coeff_size_set`, `anc_coeff_size_get`, `anc_mode_change_tool`, `anc_production_mode_set`, `free_anc_data_packet`, `alloc_anc_data_packet`, `anc_data_catch`, `anc_adaptive_ff_ref_data_save`, `anc_coeff_fill`, `anc_adaptive_ff_ref_data_get`, `anc_adaptive_ff_ref_data_free`, `anc_adaptive_fb_ref_data_get`, `anc_coeff_check`, `audio_anc_pow_get`, `audio_anc_pow_export_time`, `audio_anc_pow_export_en`, `audio_anc_ffgain_set`, `audio_anc_fbgain_set`, `audio_anc_fr_format`, `audio_anc_biquad2ab_double`, `audio_anc_adaptive_data_printf`, `audio_anc_adaptive_data_analsis`, `anc_user_train_process`, `anc_dma_off`, `anc_dma_on_double`, `anc_dma_on_double_4ch`, `anc_dma_done_ppflag`, `icsd_get_ancsys`, `anc_sample_rate_param_map`, `audio_anc_common_param_init`, `audio_anc_dma_sel_map`, `anc_div_cic_sfr_dump`, `audio_anc_dma_add_output_handler`, `audio_anc_dma_del_output_handler`, `anc_isr_dcc_handle`, `anc_isr_sta_handle`, `anc_isr_dma_handle`, `anc_isr_afc_handle`.

### anc_adaptive

ANC adaptativo. 17 funções:

`anc_pow_adap_init`, `anc_pow_max_min_reset`, `anc_pow_range`, `anc_ref_pow_adaptive_fade_time`, `anc_err_pow_adaptive_fade_time`, `audio_anc_pow_adap_deal`, `anc_bubble_sort`, `anc_pow_adaptive_ctl`, `audio_anc_pow_adap_param_reset`, `audio_anc_pow_adap_start`, `anc_pow_detection`, `audio_anc_pow_adap_stop`, `audio_anc_power_adaptive_reset`, `audio_anc_lvl_set`, `anc_pow_adap_btspp_update`, `anc_pow_adap_fade_timer_add`, `anc_pow_adap_lvl_get`.

### anc_btspp

Recebe os quadros do protocolo por Bluetooth SPP. 16 funções:

`anc_btspp_packet_tx`, `anc_btspp_train_again`, `anc_mode_next`, `anc_cfg_btspp_update`, `anc_spp_rx_packet`, `anc_spp_event_deal`, `anc_spp_tx_packet`, `anc_train_api_set`, `anc_debug_init`, `anc_debug_uninit`, `anc_powdat_analysis`, `anc_coeff_max_get`, `anc_btspp_display_pow`, `anc_btspp_display_pow_test`, `anc_str_to_int`, `anc_change_mode_timeout`.

### anc_core

Acesso ao bloco de hardware do ANC. 69 funções:

`anc_core_mem_low_power_ctr`, `anc_core_clk_init`, `anc_core_en_get`, `anc_afc_en_get`, `anc_core_mic_sel_io_init`, `anc_inout_configuration`, `anc_core_init`, `anc_core_dcc_set`, `anc_core_drc_set`, `anc_core_howl_det_init`, `anc_core_afc_init`, `anc_core_afc_sat_ie`, `anc_core_hd_en_set`, `anc_core_hd_pow_parset`, `anc_core_howl_det_cfg_get`, `anc_core_coeff_read`, `anc_mem_rd`, `anc_core_afc_reset`, `anc_afc_hd_mem_wr`, `anc_core_iir0_channel_state`, `anc_core_iir1_channel_state`, `anc_core_iir2_channel_state`, `anc_core_coeff_ff_update`, `anc_core_bypass_coeff_write`, `anc_core_coeff_write`, `anc_core_coeff_fb_update`, `anc_core_coeff_update`, `anc_core_exit`, `anc_top_dcc_ff_set`, `anc_core_dcc_printf`, `anc_top_dcc_fb_set`, `anc_core_dcc_mode_set`, `anc_core_set_ffgain`, `anc_core_set_fbgain`, `anc_core_set_cmpgain`, `anc_top_drc_ff_set`, `anc_core_drc_printf`, `anc_core_drc_ff_set`, `dac_mux_drc_set`, `anc_core_ff_en`, `anc_core_fb_en`, `anc_core_cmp_en`, `anc_core_dac_ovld_from`, `anc_core_fade_lff_gain`, `anc_core_fade_lfb_gain`, `anc_core_fade_rff_gain`, `anc_core_fade_rfb_gain`, `anc_core_fade_cfg`, `anc_dma_set`, `anc_core_dma_set`, `anc_core_dma_stop`, `anc_core_sat_ie`, `anc_core_dma_ie`, `anc_core_dcc_ie`, `anc_core_hd_corr_ie`, `anc_core_pow_get`, `anc_core_dcc_flag_read`, `anc_core_dma_pp_buf_idle_query`, `anc_core_dma_pend_clear`, `anc_core_isr_dcc_pend_det`, `anc_core_isr_sat_pend_det`, `anc_core_isr_dma_pend_det`, `anc_core_isr_afc_pend_det`, `anc_core_isr_hd_corr_pend_get`, `anc_core_isr_hd_l_corr_pend_det`, `anc_mem_req`, `anc_wr_lib`, `anc_mem_wr_arange`, `anc_mem_wr`.

### anc_db

Lê e guarda ganhos e filtros. 4 funções:

`anc_db_init`, `anc_db_get`, `anc_db_put`, `anc_db_update`.

### anc_howling_detect

Detecção de apito. 12 funções:

`anc_howling_detect_init`, `anc_howling_detect_toggle_base`, `anc_howling_detect_cfg_update`, `anc_howling_detect_toggle`, `anc_howling_detect_app_suspend`, `anc_howling_detect_app_resume`, `anc_howling_detect_reset`, `anc_howling_detect_isr_handle`, `anc_howling_detect_ie_timer`, `anc_howling_detect_clear_cnt`, `anc_howling_detect_resume_time_add`, `anc_howling_detect_resume`.

### audio_anc_sz_fft

Análise de frequência usada pelo ANC. 8 funções:

`audio_anc_sz_fft_start`, `audio_anc_sz_fft_stop`, `audio_anc_sz_fft_outbuf_release`, `audio_anc_sz_fft_trigger`, `audio_anc_sz_fft_run`, `audio_anc_sz_fft_outbuf_get`, `audio_anc_sz_fft_debug`, `abs_fun`.

