# Glance

Overlay leggerissimo per Windows: uso e temperatura di CPU, GPU, RAM, scheda madre e dischi, sopra i giochi o sul secondo monitor. Non entra nei giochi (niente injection), quindi è sicuro con gli anti-cheat.

Scheda, video e download: [samware.it/progetti/glance](https://samware.it/progetti/glance/).

## Avvio

`glance.exe` è portatile: mettilo dove vuoi e aprilo. Al primo avvio si aprono le impostazioni.

- **Ctrl+Shift+O**: mostra o nasconde l'overlay (modificabile in Impostazioni › Sistema).
- **Icona nella barra delle applicazioni**: clic destro per mostrare l'overlay, spostarlo, aprire le impostazioni o uscire.
- **Riaprire `glance.exe`** mentre è già attivo apre le impostazioni.
- **Lingua**: italiano o inglese, in Impostazioni › Sistema. Con «Automatica» segue la lingua di Windows (è la scelta di base per chi installa Glance da zero).
- Le impostazioni sono salvate in `%APPDATA%\Glance\config.json`.

## Cosa legge e da dove

| Componente | Senza driver | Con PawnIO (come amministratore) |
|---|---|---|
| CPU | uso, clock | temperatura, watt |
| GPU NVIDIA | uso, temperatura, clock, VRAM, watt, ventola | — |
| RAM | uso, GB usati | temperatura (solo DDR5 su AMD) |
| Scheda madre | — | temperature, ventole (in arrivo) |
| Dischi NVMe/SSD/HDD | uso, temperatura | — |

I dati non selezionati non vengono letti. Dove un dato manca l'overlay mostra "—".

## Installare PawnIO (per le temperature della CPU)

PawnIO è un driver firmato e open source che permette di leggere i sensori della CPU e della scheda madre.

Il modo più semplice è da Glance: nelle impostazioni premi **Installa PawnIO** (oppure **Scarica i moduli**, se il driver c'è già).
Glance fa tutto da solo:

1. scarica l'installer ufficiale dai rilasci GitHub dell'autore e lo avvia solo se la firma digitale è valida e intestata a namazso.eu; tu confermi la richiesta di Windows e segui l'installazione;
2. scarica l'ultimo pacchetto dei moduli ed estrae i file `.bin` in `%APPDATA%\Glance\modules`;
3. si riavvia come amministratore e riapre le impostazioni con le temperature attive.

Per scaricare ed estrarre usa `curl.exe` e `tar.exe`, già presenti in Windows 10 e 11.

A mano: installa PawnIO da [pawnio.eu](https://pawnio.eu), poi copia i file `.bin` del [rilascio PawnIO.Modules](https://github.com/namazso/PawnIO.Modules/releases) in una cartella `modules` accanto a `glance.exe` o in `%APPDATA%\Glance\modules`.

Con **Avvio con Windows** attivo Glance parte già come amministratore, senza richieste.

## Compilare

Serve Rust con il toolchain MSVC.

```powershell
cargo build --release
```

L'eseguibile è in `target\release\glance.exe`. `glance.exe --probe` stampa l'hardware rilevato e alcune letture, utile per controllare i sensori.

## Licenza

Glance è software libero: puoi usarlo, studiarlo, modificarlo e ridistribuirlo secondo i termini della [GNU General Public License versione 3](LICENSE). Chi distribuisce una versione modificata deve renderne disponibile il codice sorgente, sempre sotto GPL 3.0.

Copyright © 2026 Sam ([jesseaims](https://github.com/jesseaims)).

Esclusi dalla licenza:

- **Logo e icone**: `logo.jpg` e le immagini ricavate (`resources/glance.ico`, `resources/glance-256.png`, `resources/logo-512.png`) raffigurano un personaggio di proprietà dei rispettivi titolari. Non sono coperti dalla GPL e non ne concedo alcun diritto di riuso.
- **Font Geist** (`assets/fonts/`): di Vercel, distribuito con la sua licenza [SIL Open Font License 1.1](assets/fonts/OFL.txt).

Componenti di terze parti usati da Glance:

- [Slint](https://slint.dev), la libreria della finestra impostazioni, usata secondo la GPL 3.0.
- Il driver [PawnIO](https://pawnio.eu) e i suoi moduli non sono inclusi: Glance li scarica dalle fonti ufficiali dell'autore, ognuno con la propria licenza.
