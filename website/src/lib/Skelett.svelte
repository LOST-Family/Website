<script lang="ts">
    // Platzhalter in der Form des Inhalts (Lauf ui-gefuehl, 21.12.2026; DESIGN.md „Gefühlte Geschwindigkeit“).
    // art="zeilen": Listenzeilen wie .zeile (Wappen, Name, Tag, Zahl rechts) – Clans, Mitglieder, Tickets.
    // art="text":   ein paar Textzeilen.
    // art="kopf":   Seitenkopf einer Detailseite (Wappen + Name groß, Kennzahlen darunter).
    // Stil in app.css (.skelett/.sk); Maße hier im Bauteil, damit die Höhe ungefähr der echten entspricht.
    export let art: 'zeilen' | 'text' | 'kopf' = 'zeilen';
    export let anzahl = 5;
    export let rund = true;
    export let titel = 'Wird geladen';
    /** Zeilen höher als eine Listenzeile (z. B. Account-Karten), in px */
    export let hoch = false;
</script>

<div class="skelett" role="status" aria-busy="true">
    <span class="nur-vorleser">{titel} …</span>
    {#if art === 'zeilen'}
        <div class="sk-liste" aria-hidden="true">
            {#each Array(anzahl) as _, i}
                <div class="sk-zeile" class:ohne-bild={!rund} class:hoch>
                    {#if rund}<span class="sk rund bild"></span>{/if}
                    <span class="mitte">
                        <span class="sk name" class:w1={i % 4 === 0} class:w2={i % 4 === 1} class:w3={i % 4 === 2} class:w4={i % 4 === 3}></span>
                        <span class="sk klein"></span>
                    </span>
                    <span class="sk rechts"></span>
                </div>
            {/each}
        </div>
    {:else if art === 'kopf'}
        <div class="sk-kopf" aria-hidden="true">
            <div class="sk-titel">
                <span class="sk rund wappen"></span>
                <span class="sk gross"></span>
            </div>
            <span class="sk zeile-text"></span>
            <span class="sk zeile-text kurz"></span>
            <div class="sk-zahlen">
                {#each Array(4) as _}
                    <span class="zahl"><span class="sk wert"></span><span class="sk etikett"></span></span>
                {/each}
            </div>
        </div>
    {:else}
        <div aria-hidden="true">
            {#each Array(anzahl) as _, i}
                <span class="sk zeile-text" class:kurz={i === anzahl - 1}></span>
            {/each}
        </div>
    {/if}
</div>

<style>
    .sk-liste {
        border-top: 1px solid var(--linie);
    }
    .sk-zeile {
        display: grid;
        grid-template-columns: 44px minmax(0, 1fr) 96px;
        gap: 20px;
        align-items: center;
        /* gleiche Höhe wie .zeile in stil.css: 14px + Inhalt + 14px */
        min-height: 77px;
        padding: 14px 0;
        border-bottom: 1px solid var(--linie);
    }
    .sk-zeile.ohne-bild {
        grid-template-columns: minmax(0, 1fr) 96px;
    }
    /* Account-Karten im Konto: Kopfzeile plus Kennzahlen darunter */
    .sk-zeile.hoch {
        min-height: 184px;
        align-items: start;
    }
    .bild {
        width: 44px;
        height: 44px;
    }
    .mitte {
        display: grid;
        gap: 8px;
    }
    .name {
        height: 22px;
    }
    .w1 { width: 48%; }
    .w2 { width: 36%; }
    .w3 { width: 56%; }
    .w4 { width: 42%; }
    .klein {
        height: 12px;
        width: 24%;
        min-width: 72px;
    }
    .rechts {
        height: 14px;
        width: 80px;
        justify-self: end;
    }
    .zeile-text {
        height: 14px;
        margin: 10px 0;
        width: 100%;
        max-width: 60ch;
    }
    .zeile-text.kurz {
        width: 55%;
    }
    .sk-kopf {
        padding: 48px var(--rand) 40px;
        border-bottom: 1px solid var(--linie);
    }
    .sk-titel {
        display: flex;
        align-items: center;
        gap: 20px;
        margin-bottom: 24px;
    }
    .wappen {
        width: 72px;
        height: 72px;
        flex: none;
    }
    .gross {
        height: 56px;
        width: min(420px, 60%);
    }
    .sk-zahlen {
        display: grid;
        grid-template-columns: repeat(4, minmax(0, 1fr));
        gap: 24px;
        margin-top: 32px;
    }
    .zahl {
        display: grid;
        gap: 8px;
    }
    .wert {
        height: 32px;
        width: 70%;
    }
    .etikett {
        height: 12px;
        width: 45%;
    }
    @media (max-width: 900px) {
        .sk-zeile {
            grid-template-columns: 36px minmax(0, 1fr) 72px;
            gap: 14px;
            min-height: 69px;
        }
        .sk-zeile.ohne-bild {
            grid-template-columns: minmax(0, 1fr) 72px;
        }
        .bild {
            width: 36px;
            height: 36px;
        }
        .rechts {
            width: 60px;
        }
        .wappen {
            width: 56px;
            height: 56px;
        }
        .gross {
            height: 44px;
        }
        .sk-zahlen {
            grid-template-columns: repeat(2, minmax(0, 1fr));
        }
    }
</style>
