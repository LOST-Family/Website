<script lang="ts">
    // Kopf der Clan-Detailseiten im Vereinsheim (Lauf vereinsheim-rest/clans, 21.12.2026):
    // links der Clan als großer Filzwimpel an seinem Stab (Farbe nach Spiel, wie auf der
    // Startseite), rechts Name, Tag, Beschreibung und die Kennzahlen groß und ruhig.
    // Höchstens ein Filzband als Abzeichen (z. B. die CWL-Liga). Der Wimpel ist Bild, nicht
    // antippbar; antippbar ist nur der Rückweg (Messing).
    import type { ClanSpiel } from './clans-daten';

    export let typ: ClanSpiel;
    export let wappen: string | undefined = undefined;
    export let name: string;
    export let tag: string;
    export let beschreibung: string = '';
    export let zurueck: string;
    export let onZurueck: () => void;
    export let zahlen: { wert: string; etikett: string }[] = [];
    export let eckdaten: { etikett: string; wert: string }[] = [];
    export let band: string | null = null;

    // Supercell-Beschreibungen tragen \r\n und Einrückungen; Zeilen bleiben, Ränder nicht.
    $: text = beschreibung
        .split(/\r?\n/)
        .map((z) => z.trim())
        .filter(Boolean)
        .join('\n');
    let wappenWeg = false;
    $: if (wappen) wappenWeg = false;
</script>

<header class="kk">
    <button class="hm-link kk-zurueck" on:click={onZurueck}><span aria-hidden="true">←</span> {zurueck}</button>
    <div class="kk-haupt">
        <div class="kk-wimpel {typ}" aria-hidden="true">
            <span class="kk-stab"></span>
            <span class="kk-fahne">
                {#if wappen && !wappenWeg}
                    <img src={wappen} alt="" width="128" height="128" decoding="async" on:error={() => (wappenWeg = true)} />
                {/if}
            </span>
        </div>
        <div class="kk-text">
            <h1 class="hm-titel kk-name">{name}</h1>
            <p class="kk-unter">
                <span class="mono kk-tag">{tag}</span>
                {#if band}<span class="hm-band {typ === 'coc' ? '' : typ}">{band}</span>{/if}
            </p>
        </div>
        {#if text}
            <p class="kk-beschr">{text}</p>
        {/if}
        {#if zahlen.length}
            <dl class="kk-zahlen" class:fuenf={zahlen.length > 4}>
                {#each zahlen as z}
                    <div>
                        <dt>{z.etikett}</dt>
                        <dd>{z.wert}</dd>
                    </div>
                {/each}
            </dl>
        {/if}
        {#if eckdaten.length}
            <dl class="kk-eck">
                {#each eckdaten as e}
                    <div>
                        <dt>{e.etikett}</dt>
                        <dd>{e.wert}</dd>
                    </div>
                {/each}
            </dl>
        {/if}
    </div>
</header>

<style>
    .kk {
        padding: 16px 0 40px;
    }
    .kk-zurueck {
        gap: 8px;
        margin-bottom: 16px;
    }
    .kk-haupt {
        display: grid;
        grid-template-columns: 192px minmax(0, 1fr);
        grid-template-areas:
            'wimpel text'
            'wimpel beschr'
            'wimpel zahlen'
            'wimpel eck';
        grid-template-rows: auto auto auto 1fr;
        column-gap: 56px;
        align-items: start;
    }

    /* Der Wimpel: Stab aus dunklem Holz, darunter der Filz mit dem Wappen */
    .kk-wimpel {
        grid-area: wimpel;
        position: relative;
        width: 192px;
        padding-top: 10px;
        --filz: var(--filz-coc);
    }
    .kk-wimpel.cr { --filz: var(--filz-cr); }
    .kk-wimpel.bs { --filz: var(--filz-bs); }
    .kk-stab {
        position: absolute;
        top: 2px;
        left: 0;
        right: 0;
        height: 10px;
        border-radius: 5px;
        background: var(--holz-leiste);
        box-shadow:
            inset 0 1px 0 rgb(242 233 216 / 0.12),
            0 2px 4px rgb(10 7 4 / 0.5);
    }
    .kk-fahne {
        margin: 0 12px;
        display: flex;
        justify-content: center;
        height: 280px;
        padding-top: 36px;
        background: var(--filz);
        clip-path: polygon(0 0, 100% 0, 100% 100%, 50% 80%, 0 100%);
        rotate: -0.6deg;
        transform-origin: 50% 0;
        filter: drop-shadow(0 8px 12px rgb(10 7 4 / 0.35));
    }
    .kk-fahne img {
        width: 128px;
        height: 128px;
        object-fit: contain;
        filter: drop-shadow(0 3px 3px rgb(20 12 6 / 0.45));
    }

    .kk-text {
        grid-area: text;
        min-width: 0;
        padding-top: 8px;
    }
    .kk-name {
        overflow-wrap: anywhere;
    }
    .kk-unter {
        display: flex;
        align-items: center;
        flex-wrap: wrap;
        gap: 8px 20px;
        margin-top: 12px;
    }
    .kk-tag {
        font-size: 0.875rem;
    }
    /* sehr schmale Handys: das Band darf umbrechen statt über den Rand zu ragen */
    .kk-unter .hm-band {
        max-width: 100%;
    }
    @media (max-width: 380px) {
        .kk-unter .hm-band {
            white-space: normal;
        }
    }
    .kk-beschr {
        grid-area: beschr;
        margin-top: 16px;
        max-width: 62ch;
        font-size: var(--h-s);
        color: #e0d5c0;
        white-space: pre-line;
        overflow-wrap: anywhere;
        text-wrap: pretty;
    }

    dl {
        margin: 0;
    }
    .kk-zahlen {
        grid-area: zahlen;
        display: grid;
        grid-template-columns: repeat(4, minmax(0, max-content));
        gap: 16px 56px;
        margin-top: 32px;
    }
    .kk-zahlen.fuenf {
        grid-template-columns: repeat(5, minmax(0, max-content));
        column-gap: 44px;
    }
    .kk-zahlen div {
        display: flex;
        flex-direction: column-reverse;
        min-width: 0;
    }
    .kk-zahlen dd {
        margin: 0;
        font-size: clamp(2.25rem, 4.2vw, 3.5rem);
        font-weight: 700;
        line-height: 1;
        letter-spacing: -0.02em;
        font-variant-numeric: tabular-nums;
        white-space: nowrap;
    }
    .kk-zahlen dt {
        margin-top: 6px;
        font-size: var(--h-s);
        color: var(--leise);
    }
    .kk-eck {
        grid-area: eck;
        display: flex;
        flex-wrap: wrap;
        gap: 8px 40px;
        margin-top: 28px;
        padding-top: 16px;
        border-top: 1px solid var(--linie);
        font-size: var(--h-s);
    }
    .kk-eck div {
        display: flex;
        gap: 8px;
    }
    .kk-eck dt {
        color: var(--leise);
    }
    .kk-eck dd {
        margin: 0;
    }

    @media (max-width: 1100px) {
        .kk-zahlen,
        .kk-zahlen.fuenf {
            grid-template-columns: repeat(3, minmax(0, max-content));
        }
    }
    @media (max-width: 800px) {
        .kk {
            padding-bottom: 32px;
        }
        .kk-haupt {
            grid-template-columns: 104px minmax(0, 1fr);
            grid-template-areas:
                'wimpel text'
                'beschr beschr'
                'zahlen zahlen'
                'eck eck';
            grid-template-rows: auto;
            align-items: center;
            column-gap: 20px;
        }
        .kk-wimpel {
            width: 104px;
        }
        .kk-stab {
            height: 8px;
        }
        .kk-fahne {
            margin: 0 7px;
        }
        .kk-fahne {
            height: 152px;
            padding-top: 20px;
        }
        .kk-fahne img {
            width: 68px;
            height: 68px;
        }
        .kk-text {
            padding-top: 4px;
        }
        .kk-unter {
            gap: 8px 12px;
            margin-top: 8px;
        }
        .kk-beschr {
            margin-top: 20px;
        }
        .kk-zahlen,
        .kk-zahlen.fuenf {
            grid-template-columns: repeat(2, minmax(0, 1fr));
            gap: 20px 24px;
            margin-top: 24px;
        }
        .kk-eck {
            gap: 4px 24px;
            margin-top: 24px;
        }
    }
</style>
