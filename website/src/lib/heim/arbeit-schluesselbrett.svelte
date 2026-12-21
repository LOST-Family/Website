<script lang="ts">
    // Schlüsselbrett für „Seite nicht gefunden“ (Lauf vereinsheim-rest, Teil arbeit): drei Haken mit Schlüssel,
    // am vierten hängt nichts – darunter steht eingraviert die gesuchte Adresse. Holz wie die CWL-Tafel,
    // Schlüssel in Eisen (kein Messing, nicht antippbar). Reines Bild, deshalb aria-hidden.
    export let pfad = '';
    const haken = ['Clans', 'CWL', 'Events'];
</script>

<div class="ar-brettbild" aria-hidden="true">
    <div class="haken-reihe">
        {#each haken as name}
            <div class="platz">
                <span class="haken"></span>
                <svg class="schluessel" viewBox="0 0 24 64">
                    <circle cx="12" cy="11" r="8" fill="none" stroke="currentColor" stroke-width="3.2" />
                    <path d="M12 19v38M12 44h7M12 52h5" fill="none" stroke="currentColor" stroke-width="3.2" stroke-linecap="round" />
                </svg>
                <span class="schrift">{name}</span>
            </div>
        {/each}
        <div class="platz leer">
            <span class="haken"></span>
            <span class="luecke"></span>
            <span class="schrift">{pfad}</span>
        </div>
    </div>
</div>

<style>
    .ar-brettbild {
        width: min(100%, 400px);
        padding: 24px 16px 20px;
        border-radius: 4px;
        background: var(--holz-tafel);
        box-shadow:
            inset 0 0 0 1px var(--gold-linie),
            0 0 0 8px var(--holz-leiste),
            0 0 0 9px rgb(242 233 216 / 0.1),
            0 18px 36px 8px rgb(10 7 4 / 0.35);
        user-select: none;
    }
    .haken-reihe {
        padding-top: 4px;
        display: grid;
        grid-template-columns: repeat(4, minmax(0, 1fr));
        gap: 8px;
    }
    .platz {
        display: grid;
        justify-items: center;
        gap: 4px;
        min-width: 0;
    }
    /* Haken: kurzer Eisenstift, der aus dem Brett ragt */
    .haken {
        width: 8px;
        height: 16px;
        border-radius: 2px 2px 4px 4px;
        background: #5f5244;
        box-shadow:
            inset 0 1px 0 rgb(242 233 216 / 0.25),
            0 2px 2px rgb(10 7 4 / 0.5);
    }
    .schluessel {
        width: 28px;
        height: 76px;
        margin-top: -10px;
        color: #a3957f;
        filter: drop-shadow(0 2px 1px rgb(10 7 4 / 0.5));
    }
    .luecke {
        height: 66px;
    }
    .schrift {
        max-width: 100%;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
        color: #bcae96;
        font-size: var(--h-s);
        text-shadow: 0 -1px 0 rgb(10 7 4 / 0.7);
    }
    .leer .schrift {
        color: var(--text);
        font-weight: 700;
    }
</style>
