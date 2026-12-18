---
version: 1
slug: "ui-settings-slint"
primary_target: "ui/settings.slint"
related_targets: ["src/overlay.rs"]
---

# Glance: overlay + finestra impostazioni

**Scope:** l'overlay in gioco (Direct2D, `src/overlay.rs`) e la finestra impostazioni (Slint, `ui/settings.slint`). Mode: operate. Pubblico: il proprietario, un giocatore su PC. Compito: leggere carico e temperature in meno di un secondo; ritoccare spesso cosa mostrare e dove.

**Constraints:** niente look gamer aggressivo, niente muri di numeri, overlay mai vistoso in gioco, impostazioni non dispersive (una finestra, tre schede, anteprima sempre visibile). Testi in italiano.

## Direction contract

**THESIS:** Il numero è il manifesto. Glance imposta ogni valore come un manifesto dello Stile tipografico internazionale: numerali grandi e tabulari, etichette piccole, una griglia modulare rigorosa, colore solo quando significa qualcosa. Rifiuta l'estetica HUD/gamer al neon e il cruscotto pieno di riquadri.

**OWN-WORLD:** (tavolozza "Notte e crema", presa dal logo)
- **Superfici:** fondo blu notte #0B1019, barra superiore #0E1420, pannello #111826, rialzo #151D2C, filetti #212B3C.
- **Testo:** crema #F3E9DA, morbido #C9C3B8, attenuato #93A0B4, tenue #5A6578.
- **Colori di significato:** l'accento è l'azzurro dei capelli #8CA0BB (scelta e selezione, personalizzabile tra #8CA0BB, #6FA8B8, #9C8FC9, #7FA88E, #A9B6CC), l'ambra #E2AB50 è l'avviso, il rosso #D0503F è il critico.
- **Filo del colletto:** il rosso #8E2F27 solo come filo (3 px sul bordo alto della finestra, 2 px a sinistra della riga selezionata), mai per uno stato.
- **Marchio:** il logo (`logo.jpg`) è l'icona dell'app e compare a 30 px accanto a "Glance" nella barra superiore.
- **Carattere:** un solo grottesco neutro (Geist) con cifre tabulari.
- **Componenti:** interruttori, segmenti, chip di dati con contorno, schede sottolineate dall'accento.
- **Forma e spazio:** angoli 6-8 px, nessuna ombra decorativa, spazio generoso tra i gruppi.

**STORY:** Apri le impostazioni, vedi subito l'anteprima reale del monitor con l'overlay. Accendi o spegni un componente, attivi o disattivi un dato con un chip e lo vedi cambiare dal vivo. Clicchi un riquadro della griglia del monitor per spostarlo, chiudi e torni a giocare.

**FIRST VIEWPORT:**
- **Barra superiore (56 px):** a sinistra il marchio "Glance", a destra la scorciatoia e l'interruttore "Overlay visibile".
- **Colonna sinistra (540 px):** "Anteprima". Il monitor in 16:9 disegnato come griglia 3×3 tratteggiata, con l'overlay dal vivo nel modulo scelto, contornato dall'accento. Sotto: Monitor (segmenti), Layout (segmenti), Posizione ("Sposta a mano", margine).
- **Colonna destra:** le schede Componenti / Aspetto / Sistema. Componenti è una riga per componente: interruttore, nome, modello e chip dei dati. La riga selezionata è rialzata e mostra le soglie. In fondo, l'avviso su PawnIO come riquadro intero, con il pulsante "Installa PawnIO".
- **Signature:** il monitor come griglia modulare, dove l'overlay scatta da un modulo all'altro.

**FORM:** Notte e crema: la struttura del Manifesto svizzero (posizione 6 nella lista ordinata dei mondi radicati, seed:af77389c5f258c66) ricolorata con i colori del logo. Scelta dalla pagina di decisione del secondo giro (`.impeccable/mocks/decision/`, schizzo `grounded-notte.html`); i file del primo giro sono archiviati in `.impeccable/mocks/decision-round1/`. Gli accenti precedenti (#5B8CFF, #7FD6B4) passano a #8CA0BB al caricamento della configurazione.

**Raise (dalle direzioni sfidanti):**
- *specimen variabile:* gerarchia nell'overlay solo per scala e peso, niente cornici né icone.
- *segnaletica aeroporto:* ogni colore ha un solo significato.
- *catalogo streaming:* la riga in modifica si evidenzia anche nell'anteprima.
- *notazione della danza:* un'eventuale barra d'uso lunga esattamente quanto la percentuale.
- *bitmap Emigre:* overlay allineato a pixel interi.
- *griglia Crouwel:* in modalità sposta la griglia si vede e l'overlay scatta tra i moduli.

**FINISH:** "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"
