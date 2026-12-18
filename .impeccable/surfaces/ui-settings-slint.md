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

**OWN-WORLD:**
- **Superfici:** inchiostro quasi nero (#111214), pannello #18191C, rialzo #202125, filetti #2A2B30.
- **Testo:** bianco carta #F1EFE9, attenuato #8E8D88.
- **Colori di significato:** l'accento è il blu segnale #5B8CFF (scelta e selezione, personalizzabile), l'ambra #F2B33D è l'avviso, il rosso #FF5A4E è il critico.
- **Carattere:** un solo grottesco neutro (Geist) con cifre tabulari.
- **Componenti:** interruttori, segmenti, chip di dati con contorno, schede sottolineate dall'accento.
- **Forma e spazio:** angoli 6-8 px, nessuna ombra decorativa, spazio generoso tra i gruppi.

**STORY:** Apri le impostazioni, vedi subito l'anteprima reale del monitor con l'overlay. Accendi o spegni un componente, attivi o disattivi un dato con un chip e lo vedi cambiare dal vivo. Clicchi un riquadro della griglia del monitor per spostarlo, chiudi e torni a giocare.

**FIRST VIEWPORT:**
- **Barra superiore (56 px):** a sinistra il marchio "Glance", a destra la scorciatoia e l'interruttore "Overlay visibile".
- **Colonna sinistra (540 px):** "Anteprima". Il monitor in 16:9 disegnato come griglia 3×3 tratteggiata, con l'overlay dal vivo nel modulo scelto, contornato dall'accento. Sotto: Monitor (segmenti), Layout (segmenti), Posizione ("Sposta a mano", margine).
- **Colonna destra:** le schede Componenti / Aspetto / Sistema. Componenti è una riga per componente: interruttore, nome, modello e chip dei dati. La riga selezionata è rialzata e mostra le soglie. In fondo, l'avviso su PawnIO come riquadro intero, con il pulsante "Installa PawnIO".
- **Signature:** il monitor come griglia modulare, dove l'overlay scatta da un modulo all'altro.

**FORM:** Manifesto svizzero, posizione 6 nella lista ordinata dei mondi radicati. seed:af77389c5f258c66

**Raise (dalle direzioni sfidanti):**
- *specimen variabile:* gerarchia nell'overlay solo per scala e peso, niente cornici né icone.
- *segnaletica aeroporto:* ogni colore ha un solo significato.
- *catalogo streaming:* la riga in modifica si evidenzia anche nell'anteprima.
- *notazione della danza:* un'eventuale barra d'uso lunga esattamente quanto la percentuale.
- *bitmap Emigre:* overlay allineato a pixel interi.
- *griglia Crouwel:* in modalità sposta la griglia si vede e l'overlay scatta tra i moduli.

**FINISH:** "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"
