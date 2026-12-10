<script lang="ts">
    // Eine Clanzeile der Startseite. Klick öffnet die Detailseite (wie bisher
    // über on:navigate), Strg-/Mittelklick öffnet sie normal in neuem Tab.
    import { createEventDispatcher } from 'svelte';
    import type { GameType } from './auth';
    import { getClanBadgeUrl, wappenKlein } from './clanDisplay';

    export let clan: any;
    export let nr: number;
    export let gameType: GameType = 'coc';
    export let kapazitaet: number = 50;
    export let mitglieder: number | null = null;
    export let theme: 'dark' | 'light' = 'dark';

    const dispatch = createEventDispatcher();

    $: pfad = `${gameType}/clan/${(clan.tag || '').replace('#', '')}`;
    $: badge = wappenKlein(getClanBadgeUrl(clan));
    $: frei = mitglieder === null ? null : kapazitaet - mitglieder;

    function klick(e: MouseEvent) {
        if (e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
        e.preventDefault();
        dispatch('navigate', pfad);
    }
</script>

<a class="zeile" href={'/' + pfad} on:click={klick}>
    <span class="nr mono leise">{String(nr).padStart(2, '0')}</span>
    {#if badge}
        <img src={badge.src} srcset={badge.srcset} sizes="44px" alt="" width="44" height="44" loading="lazy" />
    {:else}
        <span></span>
    {/if}
    <span>
        <span class="name">{clan.nameDB}</span>
        <span class="tag mono leise">{clan.tag}</span>
    </span>
    <span class="zahl mono">{mitglieder === null ? '' : `${mitglieder}/${kapazitaet}`}</span>
    <span class="platz">
        {#if frei === null}
            {''}
        {:else if frei <= 0}
            <span class="status-voll">Voll</span>
        {:else}
            {frei} {frei === 1 ? 'Platz' : 'Plätze'} frei
        {/if}
    </span>
    <svg class="pf" viewBox="0 0 16 16" aria-hidden="true"><path d="M3 8h10M9 4l4 4-4 4" stroke="currentColor" stroke-width="1.6" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>
</a>
