<script lang="ts">
    import { createEventDispatcher, onMount, onDestroy } from 'svelte';
    import { user, loading, login, logout } from './auth';
    import { ticketGuilds, verwaltungVerfuegbar } from './tickets';

    export let aktiv: string = '';

    let mobileMenuOpen = false;
    let userClans: {
        tag: string;
        name: string;
        gameType: string;
        badgeUrl?: string;
    }[] = [];

    const apiBaseUrl =
        import.meta.env.VITE_API_BASE_URL !== undefined
            ? import.meta.env.VITE_API_BASE_URL
            : 'http://localhost:8888';

    const dispatch = createEventDispatcher<{ navigate: string }>();

    function navigate(page: string) {
        dispatch('navigate', page);
        mobileMenuOpen = false;
    }

    function toggleMobileMenu() {
        mobileMenuOpen = !mobileMenuOpen;
    }

    $: if (typeof document !== 'undefined' && document.body) {
        if (mobileMenuOpen) {
            document.body.classList.add('no-scroll');
        } else {
            document.body.classList.remove('no-scroll');
        }
    }

    onDestroy(() => {
        if (typeof document !== 'undefined') {
            document.body.classList.remove('no-scroll');
        }
    });

    async function fetchUserClans() {
        if (!$user) return;
        try {
            const [accountsRes, cocClansRes, crClansRes, bsClansRes] =
                await Promise.all([
                    fetch(`${apiBaseUrl}/api/me/accounts`, {
                        credentials: 'include',
                    }),
                    fetch(`${apiBaseUrl}/api/coc/clans`, {
                        credentials: 'include',
                    }),
                    fetch(`${apiBaseUrl}/api/cr/clans`, {
                        credentials: 'include',
                    }),
                    fetch(`${apiBaseUrl}/api/bs/clans`, {
                        credentials: 'include',
                    }),
                ]);

            const accounts = accountsRes.ok
                ? await accountsRes.json()
                : { coc: [], cr: [], bs: [] };
            const cocClans = cocClansRes.ok ? await cocClansRes.json() : [];
            const crClans = crClansRes.ok ? await crClansRes.json() : [];
            // Ist der BS-Bot nicht konfiguriert, meldet die Route 503 — dann
            // bleibt die Liste leer und der Rest der Kopfzeile unberuehrt.
            const bsClans = bsClansRes.ok ? await bsClansRes.json() : [];

            const officialCocTags = new Set(
                cocClans.map((c: any) => c.tag.toUpperCase()),
            );
            const officialCrTags = new Set(
                crClans.map((c: any) => c.tag.toUpperCase()),
            );
            const officialBsTags = new Set(
                bsClans.map((c: any) => c.tag.toUpperCase()),
            );

            const badgeMap = new Map<string, string>();
            cocClans.forEach((c: any) => {
                if (c.badgeUrl) badgeMap.set(c.tag.toUpperCase(), c.badgeUrl);
            });
            crClans.forEach((c: any) => {
                if (c.badgeUrl) badgeMap.set(c.tag.toUpperCase(), c.badgeUrl);
            });
            bsClans.forEach((c: any) => {
                const url = c.badgeUrl || c.badgeUrls?.small;
                if (url) badgeMap.set(c.tag.toUpperCase(), url);
            });

            const clansMap = new Map<
                string,
                { tag: string; name: string; gameType: string; index: number }
            >();

            // Process Clash of Clans accounts
            const cocAccounts =
                accounts.coc || (Array.isArray(accounts) ? accounts : []);
            cocAccounts.forEach((acc: any) => {
                // Better clan detection: prioritize upstream data (upstream_clan or clanDB)
                const clan =
                    acc.upstream_clan && acc.upstream_clan.tag
                        ? acc.upstream_clan
                        : acc.clanDB && acc.clanDB.tag
                          ? acc.clanDB
                          : null;

                if (clan) {
                    const tag = clan.tag.toUpperCase();
                    if (officialCocTags.has(tag)) {
                        const clanData = cocClans.find(
                            (c: any) => c.tag.toUpperCase() === tag,
                        );
                        clansMap.set(`coc-${tag}`, {
                            tag: clan.tag,
                            name: clan.name,
                            gameType: 'coc',
                            index: clanData?.index || 0,
                        });
                    }
                }
            });

            // Process Clash Royale accounts
            const crAccounts = accounts.cr || [];
            crAccounts.forEach((acc: any) => {
                // Better clan detection: prioritize upstream data (upstream_clan or clanDB)
                const clan =
                    acc.upstream_clan && acc.upstream_clan.tag
                        ? acc.upstream_clan
                        : acc.clanDB && acc.clanDB.tag
                          ? acc.clanDB
                          : null;

                if (clan) {
                    const tag = clan.tag.toUpperCase();
                    if (officialCrTags.has(tag)) {
                        const clanData = crClans.find(
                            (c: any) => c.tag.toUpperCase() === tag,
                        );
                        clansMap.set(`cr-${tag}`, {
                            tag: clan.tag,
                            name: clan.name,
                            gameType: 'cr',
                            index: clanData?.index || 0,
                        });
                    }
                }
            });

            // Process Brawl Stars accounts
            const bsAccounts = accounts.bs || [];
            bsAccounts.forEach((acc: any) => {
                // Brawl Stars nennt es "club" — das Backend schreibt die
                // Bot-Antwort auf clanDB um, die Supercell-Antwort nicht.
                const club =
                    acc.upstream_club && acc.upstream_club.tag
                        ? acc.upstream_club
                        : acc.club && acc.club.tag
                          ? acc.club
                          : acc.clanDB && acc.clanDB.tag
                            ? acc.clanDB
                            : null;

                if (club) {
                    const tag = club.tag.toUpperCase();
                    if (officialBsTags.has(tag)) {
                        const clubData = bsClans.find(
                            (c: any) => c.tag.toUpperCase() === tag,
                        );
                        clansMap.set(`bs-${tag}`, {
                            tag: club.tag,
                            name: club.name,
                            gameType: 'bs',
                            index: clubData?.index || 0,
                        });
                    }
                }
            });

            userClans = Array.from(clansMap.values())
                .map((info) => ({
                    tag: info.tag,
                    name: info.name,
                    gameType: info.gameType,
                    badgeUrl: badgeMap.get(info.tag.toUpperCase()),
                    index: info.index,
                }))
                .sort((a, b) => {
                    const aIdx = a.index === 0 ? 1000 : a.index || 999;
                    const bIdx = b.index === 0 ? 1000 : b.index || 999;
                    return aIdx - bIdx;
                });
        } catch (error) {
            console.error('Failed to fetch user clans:', error);
        }
    }

    $: if ($user) {
        fetchUserClans();
    } else {
        userClans = [];
    }

    // ---- Neues Design (Umzug 30.11.2026): Kopf wie website-neu/baue.py ----
    // Hauptpunkte. Svelte-Routen werden im Haus umgeschaltet, statische Seiten
    // (Events, Minecraft) sind ein gewöhnlicher Seitenaufruf.
    const punkte: { name: string; text: string; href: string; spa: boolean }[] = [
        { name: 'clans', text: 'Clans', href: '/coc/clans', spa: true },
        { name: 'cwl', text: 'CWL', href: '/coc/cwl', spa: true },
        { name: 'events', text: 'Events', href: '/events', spa: false },
        { name: 'minecraft', text: 'Minecraft', href: '/minecraft', spa: false },
    ];

    let gescrollt = false;
    let kontoOffen = false;
    let kontoKnopf: HTMLButtonElement;
    let menueKnopf: HTMLButtonElement;
    let navEl: HTMLElement;

    function geh(e: MouseEvent, ziel: string) {
        // Neuer Tab, Strg-Klick usw. bleiben normale Links.
        if (e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
        e.preventDefault();
        kontoOffen = false;
        navigate(ziel.replace(/^\//, '') || 'home');
    }

    function anzeigeName(u: { nickname: string | null; global_name: string | null; username: string }) {
        return u.nickname || u.global_name || u.username;
    }

    function rolle(r: string | null | undefined) {
        switch ((r || '').toUpperCase()) {
            case 'ADMIN': return 'Admin';
            case 'LEADER': return 'Anführer';
            case 'COLEADER': return 'Vize-Anführer';
            case 'ELDER': return 'Ältester';
            case 'MEMBER': return 'Mitglied';
            default: return 'Gast';
        }
    }

    function tasten(e: KeyboardEvent) {
        if (e.key === 'Escape') {
            if (kontoOffen) { kontoOffen = false; kontoKnopf?.focus(); }
            if (mobileMenuOpen) { mobileMenuOpen = false; menueKnopf?.focus(); }
        }
        // Fokusfalle im offenen Handy-Menü
        if (e.key === 'Tab' && mobileMenuOpen && navEl) {
            const f = [...navEl.querySelectorAll<HTMLElement>('a,button'), menueKnopf];
            const i = f.indexOf(document.activeElement as HTMLElement);
            if (e.shiftKey && i <= 0) { e.preventDefault(); f[f.length - 1].focus(); }
            else if (!e.shiftKey && i === f.length - 1) { e.preventDefault(); f[0].focus(); }
        }
    }

    function klickDraussen(e: MouseEvent) {
        if (kontoOffen && !(e.target as HTMLElement).closest('.konto')) kontoOffen = false;
    }

    async function abmelden() {
        kontoOffen = false;
        mobileMenuOpen = false;
        await logout();
    }

    onMount(() => {
        const kompakt = () => (gescrollt = scrollY > 8);
        addEventListener('scroll', kompakt, { passive: true });
        kompakt();
        return () => removeEventListener('scroll', kompakt);
    });

    $: if (mobileMenuOpen && navEl) {
        navEl.querySelector<HTMLElement>('a')?.focus();
    }

    $: kontoLinks = $user
        ? [
              { href: '/account', text: 'Verknüpfte Accounts' },
              userClans.length === 1
                  ? {
                        href: `/${userClans[0].gameType}/clan/${userClans[0].tag.replace('#', '')}`,
                        text: 'Dein Clan',
                    }
                  : { href: '/my-clans', text: 'Deine Clans' },
              ...(($ticketGuilds ?? []).length > 0 || $verwaltungVerfuegbar
                  ? [{ href: '/tickets', text: 'Tickets' }]
                  : []),
              ...($user.is_admin
                  ? [
                        { href: '/admin/clans', text: 'Alle Clans' },
                        { href: '/admin', text: 'Admin' },
                    ]
                  : []),
          ]
        : [];
</script>

<svelte:window on:keydown={tasten} on:click={klickDraussen} />

<header class="kopf" class:gescrollt>
    <a class="logo" href="/" on:click={(e) => geh(e, '/')}
        ><img src="/bilder/Lost.png" alt="LOST Family" width="30" height="30" /></a
    >
    <nav id="hauptnav" aria-label="Hauptnavigation" class:offen={mobileMenuOpen} bind:this={navEl}>
        {#each punkte as p}
            {#if p.spa}
                <a href={p.href} class:aktiv={aktiv === p.name} aria-current={aktiv === p.name ? 'page' : undefined}
                    on:click={(e) => geh(e, p.href)}>{p.text}</a
                >
            {:else}
                <a href={p.href}>{p.text}</a>
            {/if}
        {/each}
        <!-- Handy: Konto im selben Blatt, unter den Hauptpunkten -->
        {#if $user}
            <div class="konto-mobil">
                <div class="wer">
                    {#if $user.avatar}<img src={$user.avatar} alt="" width="36" height="36" />{/if}
                    <span><b>{anzeigeName($user)}</b><span class="unter">{rolle($user.highest_role)}</span></span>
                </div>
                {#each kontoLinks as l}
                    <a href={l.href} on:click={(e) => geh(e, l.href)}>{l.text}</a>
                {/each}
                <button type="button" class="abmelden" on:click={abmelden}>Abmelden</button>
            </div>
        {:else if !$loading}
            <button type="button" class="knopf zweit knopf-mobil" on:click={login}>Anmelden</button>
        {/if}
    </nav>
    <div class="rechts">
        {#if $loading}
            <span class="platzhalter" aria-hidden="true"></span>
        {:else if $user}
            <div class="konto">
                <button
                    type="button"
                    class="konto-knopf"
                    aria-expanded={kontoOffen}
                    aria-haspopup="menu"
                    bind:this={kontoKnopf}
                    on:click={() => (kontoOffen = !kontoOffen)}
                >
                    {#if $user.avatar}
                        <img src={$user.avatar} alt="" width="32" height="32" />
                    {:else}
                        <span class="initiale" aria-hidden="true">{anzeigeName($user).charAt(0).toUpperCase()}</span>
                    {/if}
                    <span class="name">{anzeigeName($user)}</span>
                </button>
                {#if kontoOffen}
                    <div class="konto-menue" role="menu">
                        <div class="wer">
                            <b>{anzeigeName($user)}</b>
                            <span class="unter">@{$user.username} · {rolle($user.highest_role)}</span>
                        </div>
                        {#each kontoLinks as l}
                            <a role="menuitem" href={l.href} on:click={(e) => geh(e, l.href)}>{l.text}</a>
                        {/each}
                        <button role="menuitem" type="button" class="abmelden" on:click={abmelden}>Abmelden</button>
                    </div>
                {/if}
            </div>
        {:else}
            <button type="button" class="knopf zweit klein" on:click={login}>Anmelden</button>
        {/if}
        <button
            class="menue"
            aria-expanded={mobileMenuOpen}
            aria-controls="hauptnav"
            bind:this={menueKnopf}
            on:click={toggleMobileMenu}>{mobileMenuOpen ? 'Schließen' : 'Menü'}</button
        >
    </div>
</header>
<!-- svelte-ignore a11y_click_events_have_key_events a11y_no_static_element_interactions -->
<div class="schleier" class:offen={mobileMenuOpen} on:click={() => (mobileMenuOpen = false)}></div>

<style>
    /* Nur was stil.css nicht hat: Konto-Knopf und -Menü. Listen mit Haarlinien statt Karte. */
    .platzhalter { display: inline-block; width: 104px; height: 44px; }
    .konto { position: relative; }
    .konto-knopf {
        display: inline-flex; align-items: center; gap: 10px; min-height: 44px;
        padding: 4px 14px 4px 4px; border-radius: 999px;
        box-shadow: inset 0 0 0 1px var(--rahmen);
        transition: background var(--t-fast) var(--ease);
    }
    .konto-knopf:hover { background: rgba(255, 255, 255, 0.06); }
    .konto-knopf img, .initiale { width: 32px; height: 32px; border-radius: 50%; }
    .initiale { display: inline-flex; align-items: center; justify-content: center; background: var(--fl); font-weight: 600; }
    .konto-knopf .name { font-size: 0.9375rem; max-width: 16ch; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    .konto-menue {
        position: absolute; right: 0; top: calc(100% + 8px); min-width: 240px; z-index: 40;
        background: var(--fl); border-radius: var(--radius); padding: 8px;
        box-shadow: inset 0 0 0 1px var(--linie), 0 16px 40px rgb(0 0 0 / 0.4);
        display: flex; flex-direction: column;
    }
    .konto-menue .wer { padding: 8px 12px 12px; border-bottom: 1px solid var(--linie); margin-bottom: 4px; display: flex; flex-direction: column; }
    .konto-menue a, .konto-menue .abmelden {
        display: flex; align-items: center; min-height: 44px; padding: 0 12px; border-radius: 8px;
        font-size: 0.9375rem; color: #c9cdd6; text-align: left;
    }
    .konto-menue a:hover, .konto-menue .abmelden:hover { background: rgba(255, 255, 255, 0.05); color: var(--text); }
    .konto-menue .abmelden { border-top: 1px solid var(--linie); border-radius: 0 0 8px 8px; margin-top: 4px; color: var(--leise); }
    .konto-mobil { display: none; }
    @media (max-width: 900px) {
        .konto { display: none; }
        .platzhalter { display: none; }
        .konto-mobil { display: flex; flex-direction: column; margin-top: 24px; }
        .konto-mobil .wer { display: flex; gap: 12px; align-items: center; padding-bottom: 8px; }
        .konto-mobil .wer img { width: 36px; height: 36px; border-radius: 50%; }
        .konto-mobil .wer > span { display: flex; flex-direction: column; }
        .konto-mobil a { font-size: var(--t-l) !important; font-weight: 500 !important; min-height: 48px !important; }
        .konto-mobil .abmelden { min-height: 48px; text-align: left; color: var(--leise); }
    }
</style>
