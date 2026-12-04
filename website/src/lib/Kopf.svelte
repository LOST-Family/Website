<script lang="ts">
    import { createEventDispatcher, onMount, onDestroy } from 'svelte';
    import { user, loading, login, logout, hasRequiredRole } from './auth';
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
            case 'LEADER': case 'PRESIDENT': return 'Anführer';
            case 'COLEADER': case 'COPRESIDENT': return 'Vize-Anführer';
            case 'ELDER': case 'SENIOR': return 'Ältester';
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
              // Roster und F2P-CWL bearbeiten: nur Vize und höher. Die echte
              // Prüfung macht der LOST Manager; das hier blendet nur ein.
              ...($user.is_admin || hasRequiredRole($user.highest_role, 'COLEADER')
                  ? [{ href: '/coc/aufstellung', text: 'Roster & CWL' }]
                  : []),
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
    /* Nur was stil.css nicht hat. */
    .platzhalter { display: inline-block; width: 104px; height: 44px; }
    /* Konto-Knopf/-Menü-Stile stehen in /stil.css (gemeinsam mit den statischen Seiten). */
    @media (max-width: 900px) {
        .platzhalter { display: none; }
    }
</style>
