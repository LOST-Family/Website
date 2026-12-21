<script lang="ts">
    // Türschild „Nur für Mitglieder“ (Lauf vereinsheim-rest, Teil arbeit): das ruhige Bild der Hinweisseiten,
    // die eine Anmeldung brauchen. Holz mit Rahmenleiste wie die CWL-Tafel, Schrift eingraviert (nicht Messing,
    // weil nicht antippbar). Reines Bild: der Text steht daneben noch einmal, deshalb aria-hidden.
</script>

<div class="ar-tuerschild" aria-hidden="true">
    <span class="schraube l"></span><span class="schraube r"></span>
    <span class="klein">Nur für</span>
    <span class="gross">Mitglieder</span>
</div>

<style>
    .ar-tuerschild {
        position: relative;
        display: grid;
        justify-items: center;
        gap: 2px;
        width: min(100%, 400px);
        padding: 32px 32px 36px;
        border-radius: 4px;
        background: var(--holz-tafel);
        box-shadow:
            inset 0 0 0 1px var(--gold-linie),
            0 0 0 8px var(--holz-leiste),
            0 0 0 9px rgb(242 233 216 / 0.1),
            0 18px 36px 8px rgb(10 7 4 / 0.35);
        text-align: center;
        user-select: none;
    }
    .klein,
    .gross {
        color: #d8ccb6;
        /* eingraviert: dunkle Kante oben, helle unten */
        text-shadow:
            0 -1px 0 rgb(10 7 4 / 0.7),
            0 1px 0 rgb(242 233 216 / 0.08);
        line-height: 1.1;
    }
    .klein {
        font-size: var(--h-m);
        letter-spacing: 0.04em;
    }
    .gross {
        /* dieselbe Stufe wie die Seitenüberschrift (.hm-titel.mittel): keine vierte Schriftgröße */
        font-size: clamp(2.25rem, 4.2vw, 3.5rem);
        font-weight: 700;
        letter-spacing: 0.01em;
    }
    .schraube {
        position: absolute;
        top: 12px;
        width: 8px;
        height: 8px;
        border-radius: 50%;
        background: #120e0a;
        box-shadow: inset 0 1px 0 rgb(242 233 216 / 0.16);
    }
    .schraube.l {
        left: 12px;
    }
    .schraube.r {
        right: 12px;
    }
</style>
