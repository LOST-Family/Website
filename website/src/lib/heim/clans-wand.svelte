<script lang="ts" module>
    export interface WandClan {
        name: string;
        tag: string;
        pfad: string;
        wappen: { src: string; srcset?: string } | null;
        mitglieder: number | null;
        /** undefined = wird noch geholt (Platz bleibt reserviert) */
        bedingung: string | undefined;
    }
</script>

<script lang="ts">
    // Wimpelwand der Clanliste (Lauf vereinsheim-rest/clans, 21.12.2026): dieselben Filzwimpel wie
    // auf der Startseite (Wimpelkette.svelte), nur größer und mit dem Kader darauf: Wappen, Name,
    // Bedingung, Belegung, frei/voll. Der Tag hängt leise unter der Spitze an der Wand.
    // Die Schnur läuft durch den Saum und hängt zwischen den Wimpeln durch; am Handy je Reihe neu.
    import { createEventDispatcher } from 'svelte';
    import { freiWort, type ClanSpiel } from './clans-daten';

    export let typ: ClanSpiel;
    export let clans: WandClan[] = [];
    export let plaetze = 50;
    export let laedt = false;
    /** Platzhalter beim Laden: so viele Wimpel, wie es vermutlich gibt */
    export let erwartet = 4;
    export let beschriftung = '';

    const dispatch = createEventDispatcher<{ navigate: string }>();
    function klick(e: MouseEvent, pfad: string) {
        if (e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
        e.preventDefault();
        dispatch('navigate', pfad);
    }
</script>

{#if laedt}
    <ul class="wz-wand {typ}" aria-hidden="true">
        {#each Array(erwartet) as _}
            <li class="wz-wimpel wz-skel"><span class="wz-fahne"></span><span class="wz-tag">&nbsp;</span></li>
        {/each}
    </ul>
{:else}
    <ul class="wz-wand {typ}" aria-label={beschriftung || undefined}>
        {#each clans as c (c.tag)}
            {@const frei = freiWort(c.mitglieder, plaetze)}
            {@const voll = frei === 'voll'}
            <li class="wz-wimpel" class:wz-voll={voll}>
                <a class="wz-fahne" href={'/' + c.pfad} on:click={(e) => klick(e, c.pfad)}>
                    {#if c.wappen}
                        <img src={c.wappen.src} srcset={c.wappen.srcset} sizes="88px" width="88" height="88" alt="" loading="lazy" decoding="async" />
                    {:else}
                        <span class="wz-ohne" aria-hidden="true"></span>
                    {/if}
                    <span class="wz-name">{c.name}</span>
                    <span class="wz-zeile wz-bed">
                        {#if c.bedingung === undefined}<span class="wz-sk" aria-hidden="true"></span>{:else}{c.bedingung || '\u00a0'}{/if}
                    </span>
                    <span class="wz-zeile wz-zahl">
                        {#if c.mitglieder === null}&nbsp;{:else}<span class="nur-vorleser">Mitglieder: </span>{c.mitglieder} von {plaetze}{/if}
                    </span>
                    <span class="wz-zeile wz-frei">{frei || '\u00a0'}</span>
                </a>
                <span class="wz-tag mono">{c.tag}</span>
            </li>
        {/each}
    </ul>
{/if}

<style>
    .wz-wand {
        --breite: 150px;
        --luecke: 18px;
        --schnur: #8a7a62;
        list-style: none;
        display: flex;
        flex-wrap: wrap;
        gap: 32px var(--luecke);
    }
    .coc { --filz: var(--filz-coc); }
    .cr { --filz: var(--filz-cr); }
    .bs { --filz: var(--filz-bs); }

    .wz-wimpel {
        position: relative;
        width: var(--breite);
        padding-top: 12px;
        display: flex;
        flex-direction: column;
        align-items: center;
    }
    /* Schnur durch den Saum … */
    .wz-wimpel::before {
        content: '';
        position: absolute;
        top: 6px;
        left: 0;
        right: 0;
        height: 2px;
        background: var(--schnur);
    }
    /* … und dazwischen leicht durchhängend */
    .wz-wimpel::after {
        content: '';
        position: absolute;
        top: 6px;
        left: 100%;
        width: var(--luecke);
        height: 8px;
        border-bottom: 2px solid var(--schnur);
        border-radius: 0 0 50% 50% / 0 0 100% 100%;
    }
    .wz-wimpel:last-child::after {
        display: none;
    }

    .wz-fahne {
        width: 100%;
        display: flex;
        flex-direction: column;
        align-items: center;
        text-align: center;
        height: 300px;
        padding: 18px 8px 64px;
        background: var(--filz);
        color: var(--text);
        clip-path: polygon(0 0, 100% 0, 100% 100%, 50% 80%, 0 100%);
        transform-origin: 50% 0;
        rotate: var(--schief, 0deg);
        transition:
            rotate 280ms cubic-bezier(0.22, 1, 0.36, 1),
            filter 120ms var(--ease);
    }
    .wz-wimpel:nth-child(odd) { --schief: 1deg; }
    .wz-wimpel:nth-child(even) { --schief: -0.8deg; }
    .wz-wimpel:nth-child(3n) { --schief: 0.3deg; }

    @media (hover: hover) {
        a.wz-fahne:hover {
            rotate: calc(var(--schief, 0deg) * -1.8);
            filter: brightness(1.12);
        }
    }
    a.wz-fahne:active {
        filter: brightness(0.95);
    }
    /* Der Wimpel ist beschnitten, deshalb trägt das Listenelement den Fokusring */
    a.wz-fahne:focus-visible {
        outline: none;
        filter: brightness(1.18);
    }
    .wz-wimpel:has(a.wz-fahne:focus-visible) {
        outline: 2px solid var(--akzent);
        outline-offset: 4px;
        border-radius: 4px;
    }

    .wz-fahne img,
    .wz-ohne {
        width: 88px;
        height: 88px;
        object-fit: contain;
        margin-bottom: 10px;
        filter: drop-shadow(0 2px 2px rgb(20 12 6 / 0.45));
    }
    .wz-name {
        font-weight: 700;
        font-size: var(--h-m);
        line-height: 1.1;
        text-wrap: balance;
        overflow-wrap: anywhere;
        min-height: 2.2em;
        display: flex;
        align-items: center;
        margin-bottom: 4px;
    }
    .wz-zeile {
        font-size: var(--h-s);
        line-height: 1.3;
        color: #eadfca;
        white-space: nowrap;
        font-variant-numeric: tabular-nums;
    }
    /* Aufnahmebedingungen können länger sein („Aufstieg aus LOST F2P 2“): zwei Zeilen statt abgeschnitten */
    .coc .wz-bed {
        white-space: normal;
        text-wrap: balance;
    }
    /* … und dafür etwas längerer Filz, sonst schneidet die Spitze „voll“ an */
    .coc .wz-fahne {
        height: 316px;
    }
    .wz-frei {
        font-weight: 700;
        color: var(--text);
    }
    .wz-sk {
        display: inline-block;
        width: 96px;
        height: 0.8em;
        border-radius: 3px;
        background: rgb(242 233 216 / 0.14);
        vertical-align: -0.05em;
    }
    .wz-tag {
        margin-top: 10px;
        font-size: 0.8125rem;
        color: var(--leise);
        white-space: nowrap;
    }

    .wz-voll .wz-fahne {
        --filz: var(--filz-voll);
    }
    .wz-voll img {
        opacity: 0.55;
        filter: grayscale(0.6);
    }
    .wz-voll .wz-name,
    .wz-voll .wz-zeile {
        color: #c2b59e;
    }

    /* Ladezustand: dieselbe Wimpelform im Holzschimmer */
    .wz-skel .wz-fahne {
        background: linear-gradient(90deg, rgb(242 233 216 / 0.05) 0%, rgb(242 233 216 / 0.1) 40%, rgb(242 233 216 / 0.05) 80%) 0 0 / 300% 100%;
        animation: skelett-schimmer 1.6s ease-in-out infinite;
    }

    @media (max-width: 1000px) {
        .wz-wand {
            --luecke: 10px;
            display: grid;
            grid-template-columns: repeat(3, minmax(0, 1fr));
            gap: 24px var(--luecke);
        }
        .wz-wimpel {
            width: auto;
        }
        .wz-wimpel:nth-child(3n)::after {
            display: none;
        }
        .wz-fahne {
            height: 236px;
            padding: 14px 4px 52px;
        }
        .wz-fahne img,
        .wz-ohne {
            width: 56px;
            height: 56px;
            margin-bottom: 6px;
        }
        .wz-name {
            font-size: var(--h-s);
            min-height: 2.3em;
            margin-bottom: 2px;
        }
        .wz-sk {
            width: 72px;
        }
        /* „ab Rathaus 14,“ passt sonst um einen Pixel nicht in eine Zeile */
        .coc .wz-bed {
            margin-inline: -3px;
        }
        .coc .wz-fahne {
            height: 260px;
        }
        .wz-tag {
            font-size: 0.75rem;
            margin-top: 8px;
        }
    }
    @media (max-width: 359px) {
        .wz-zeile {
            white-space: normal;
        }
    }
    @media (prefers-reduced-motion: reduce) {
        .wz-fahne {
            transition: none;
        }
        .wz-skel .wz-fahne {
            animation: none;
        }
        a.wz-fahne:hover {
            rotate: var(--schief, 0deg);
        }
    }
</style>
