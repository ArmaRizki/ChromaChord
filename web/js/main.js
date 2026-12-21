(() => {
  'use strict';

  /* ------------------------------------------------------------------ *
   *  Storage helpers (safe if localStorage is unavailable)
   * ------------------------------------------------------------------ */
  const storage = {
    get(key) {
      try { return localStorage.getItem(key); } catch (_) { return null; }
    },
    set(key, value) {
      try { localStorage.setItem(key, value); } catch (_) { /* ignore */ }
    },
  };

  /* ------------------------------------------------------------------ *
   *  Translations
   * ------------------------------------------------------------------ */
  const I18N = {
    en: {
      pageTitle: 'ChromaChord: Turn any song into chords',
      metaDescription: 'ChromaChord turns audio into chord charts fully on-device. Free, open source, offline, with no internet permission.',

      nav_features: 'Features',
      nav_tuner: 'Tuner',
      nav_community: 'Community',
      download: 'Download',
      lang_not_found: 'No languages found.',

      hero_h1_1: 'Turn any song into chords.',
      hero_h1_2: 'On-device, private, offline.',
      hero_subtitle: 'Open source chord detection for Android. Pick a song, get chords, and play along.',

      stat_latest: 'Latest Release',
      stat_ondevice: 'On-device',
      stat_ads: 'Ads or Trackers',
      stat_internet: 'Internet Permission',

      features_title: 'Features',
      features_subtitle: 'Everything you need to turn audio into playable chords, right on your phone.',
      f1_title: 'Chord Detection',
      f1_text: 'Pick an audio file and get a timestamped chord chart with guitar diagrams, automatically.',
      f2_title: 'Practice Tools',
      f2_text: 'Transpose, capo, simplify chords, loop any range, and slow down playback without changing pitch.',
      f3_title: 'Private by Design',
      f3_text: 'Songs are decoded in memory on your device. Nothing is uploaded, and the release APK has no INTERNET permission.',

      tuner_badge: 'Chromatic tuner',
      tuner_title: 'Tune up without another app.',
      tuner_text: "Open the tuner, play a note near your phone's microphone, and see the nearest pitch, frequency, and cents offset.",
      tuner_list_1: 'Nearest note, frequency, and a cents gauge',
      tuner_list_2: 'Real dBFS input meter and in-tune indicator',
      tuner_list_3: 'Configurable A4 reference from 400 to 480 Hz (default 440 Hz)',
      tuner_list_4: 'Microphone audio is processed in memory — never recorded or uploaded',
      tuner_in_tune: 'In tune',

      how_title: 'How It Works',
      how_subtitle: 'Zero configuration. Just pick a song and start playing.',
      step1_title: 'Install & Open',
      step1_text: 'Download the APK on your Android phone and open it.',
      step2_title: 'Pick Audio',
      step2_text: 'Choose a song from your phone through the system file picker. MP3, WAV, M4A, and more.',
      step3_title: 'Follow & Play',
      step3_text: 'Watch the active chord and diagram update as the song plays. Tap any chord to jump there or loop a range.',

      partners_title: 'Built With',
      partners_subtitle: "Open source tools and models behind ChromaChord's on-device chord engine.",
      partners_type: 'On-device engine',

      community_title: 'Community',
      community_subtitle: 'Follow development, report issues, and read the docs on GitHub.',
      community_card1: 'Project',
      social_releases: 'Releases',
      social_issues: 'Issue Tracker',
      social_readme: 'Documentation',

      faq_title: 'Frequently Asked Questions',
      q1: 'Is it really free?',
      a1: 'Yes. ChromaChord is free and open source. There are no ads, no subscriptions, and no tracking.',
      q2: 'Is my audio uploaded anywhere?',
      a2: 'Never. Songs are decoded and analyzed in memory on your device, and the release APK does not request the INTERNET permission. Only the chord chart is saved.',
      q3: 'Which devices are supported?',
      a3: 'Android 11 and newer on arm64-v8a phones. The app is built with Kotlin, Jetpack Compose, and a Rust engine.',
      q4: 'Do I need an account?',
      a4: 'No. There is no account or login. Download the APK, pick a song, and start playing.',

      footer_desc: 'Turn any song into chords on your Android phone.',
      footer_col_product: 'Product',
      footer_releases: 'Releases',
      footer_source: 'Source Code',
      footer_col_support: 'Support',
      footer_col_legal: 'Legal',
      link_privacy: 'Privacy Policy',
      footer_data_safety: 'Data Safety',
      footer_licenses: 'Third-party Licenses',
      footer_copy: '© 2026 ChromaChord.',
      footer_attr_prefix: 'Design inspired by',
    },
    id: {
      pageTitle: 'ChromaChord: Ubah lagu apa pun menjadi akor',
      metaDescription: 'ChromaChord mengubah audio menjadi bagan akor sepenuhnya di perangkat. Gratis, open source, offline, tanpa izin internet.',

      nav_features: 'Fitur',
      nav_tuner: 'Tuner',
      nav_community: 'Komunitas',
      download: 'Unduh',
      lang_not_found: 'Bahasa tidak ditemukan.',

      hero_h1_1: 'Ubah lagu apa pun menjadi akor.',
      hero_h1_2: 'Di perangkat, privat, offline.',
      hero_subtitle: 'Deteksi akor open source untuk Android. Pilih lagu, lihat akornya, dan langsung mainkan.',

      stat_latest: 'Rilis Terbaru',
      stat_ondevice: 'Di Perangkat',
      stat_ads: 'Iklan atau Pelacak',
      stat_internet: 'Izin Internet',

      features_title: 'Fitur',
      features_subtitle: 'Semua yang kamu butuhkan untuk mengubah audio menjadi akor yang bisa dimainkan, langsung di ponselmu.',
      f1_title: 'Deteksi Akor',
      f1_text: 'Pilih berkas audio dan dapatkan bagan akor berstempel waktu lengkap dengan diagram gitar, secara otomatis.',
      f2_title: 'Alat Latihan',
      f2_text: 'Transpose, capo, sederhanakan akor, ulangi rentang mana pun, dan perlambat pemutaran tanpa mengubah nada.',
      f3_title: 'Privat Sejak Dirancang',
      f3_text: 'Lagu didekode di memori perangkatmu. Tidak ada yang diunggah, dan APK rilisnya tidak memiliki izin INTERNET.',

      tuner_badge: 'Tuner kromatis',
      tuner_title: 'Setel nada tanpa aplikasi lain.',
      tuner_text: 'Buka tuner, petik nada di dekat mikrofon ponselmu, dan lihat nada terdekat, frekuensi, serta selisih cents-nya.',
      tuner_list_1: 'Nada terdekat, frekuensi, dan pengukur cents',
      tuner_list_2: 'Pengukur input dBFS nyata dan indikator pas nada',
      tuner_list_3: 'Referensi A4 dapat diatur dari 400 hingga 480 Hz (bawaan 440 Hz)',
      tuner_list_4: 'Audio mikrofon diproses di memori — tidak pernah direkam atau diunggah',
      tuner_in_tune: 'Pas nada',

      how_title: 'Cara Kerjanya',
      how_subtitle: 'Tanpa konfigurasi. Cukup pilih lagu dan mulai bermain.',
      step1_title: 'Pasang & Buka',
      step1_text: 'Unduh APK di ponsel Androidmu lalu buka.',
      step2_title: 'Pilih Audio',
      step2_text: 'Pilih lagu dari ponselmu melalui pemilih berkas sistem. MP3, WAV, M4A, dan lainnya.',
      step3_title: 'Ikuti & Mainkan',
      step3_text: 'Lihat akor aktif dan diagramnya berganti saat lagu diputar. Ketuk akor mana pun untuk melompat ke sana atau mengulang rentang.',

      partners_title: 'Dibangun Dengan',
      partners_subtitle: 'Perangkat dan model open source di balik mesin akor di perangkat ChromaChord.',
      partners_type: 'Mesin di perangkat',

      community_title: 'Komunitas',
      community_subtitle: 'Ikuti perkembangan, laporkan masalah, dan baca dokumentasi di GitHub.',
      community_card1: 'Proyek',
      social_releases: 'Rilis',
      social_issues: 'Pelacak Masalah',
      social_readme: 'Dokumentasi',

      faq_title: 'Pertanyaan yang Sering Diajukan',
      q1: 'Apakah benar-benar gratis?',
      a1: 'Ya. ChromaChord gratis dan open source. Tidak ada iklan, langganan, maupun pelacakan.',
      q2: 'Apakah audioku diunggah ke suatu tempat?',
      a2: 'Tidak pernah. Lagu didekode dan dianalisis di memori perangkatmu, dan APK rilisnya tidak meminta izin INTERNET. Hanya bagan akor yang disimpan.',
      q3: 'Perangkat apa saja yang didukung?',
      a3: 'Android 11 ke atas pada ponsel arm64-v8a. Aplikasi dibangun dengan Kotlin, Jetpack Compose, dan mesin Rust.',
      q4: 'Apakah perlu membuat akun?',
      a4: 'Tidak. Tidak ada akun atau login. Unduh APK, pilih lagu, dan mulai bermain.',

      footer_desc: 'Ubah lagu apa pun menjadi akor di ponsel Androidmu.',
      footer_col_product: 'Produk',
      footer_releases: 'Rilis',
      footer_source: 'Kode Sumber',
      footer_col_support: 'Dukungan',
      footer_col_legal: 'Legal',
      link_privacy: 'Kebijakan Privasi',
      footer_data_safety: 'Keamanan Data',
      footer_licenses: 'Lisensi Pihak Ketiga',
      footer_copy: '© 2026 ChromaChord.',
      footer_attr_prefix: 'Desain terinspirasi oleh',
    },
  };

  const LANG_LABELS = { en: 'English', id: 'Indonesia' };
  const LANG_NAMES = { en: 'English', id: 'Bahasa Indonesia' };
  const LANG_EN_NAMES = { en: 'English', id: 'Indonesian' };

  const UI_TEXT = {
    en: {
      themeToDark: 'Switch to dark mode',
      themeToLight: 'Switch to light mode',
      menuOpen: 'Open menu',
      menuClose: 'Close menu',
      langChange: 'Change language',
      langSearch: 'Search languages...',
      langList: 'Languages',
    },
    id: {
      themeToDark: 'Ganti ke mode gelap',
      themeToLight: 'Ganti ke mode terang',
      menuOpen: 'Buka menu',
      menuClose: 'Tutup menu',
      langChange: 'Ubah bahasa',
      langSearch: 'Cari bahasa...',
      langList: 'Bahasa',
    },
  };

  const html = document.documentElement;
  const pageTitle = document.getElementById('pageTitle');
  const metaDescription = document.getElementById('metaDescription');
  const themeToggle = document.getElementById('themeToggle');
  const langSwitcher = document.getElementById('langBtn') ? document.getElementById('langBtn').closest('.lang-switcher') : null;
  const langBtn = document.getElementById('langBtn');
  const langDropdown = document.getElementById('langDropdown');
  const langSearch = document.getElementById('langSearch');
  const langNotFound = document.getElementById('langNotFound');
  const currLang = document.getElementById('currLang');
  const langItems = Array.from(document.querySelectorAll('.lang-item'));
  const mobileToggle = document.getElementById('mobileToggle');
  const mobileMenu = document.getElementById('mobileMenu');
  const navbar = document.querySelector('.navbar');

  let currentLang = 'en';

  /* ------------------------------------------------------------------ *
   *  Language handling
   * ------------------------------------------------------------------ */
  function detectLanguage() {
    const saved = storage.get('lang');
    if (saved && I18N[saved]) return saved;
    const nav = (navigator.language || navigator.userLanguage || 'en').toLowerCase();
    return nav.startsWith('id') ? 'id' : 'en';
  }

  function applyLanguage(lang, persist) {
    if (!I18N[lang]) lang = 'en';
    currentLang = lang;
    const dict = I18N[lang];
    const ui = UI_TEXT[lang];

    html.lang = lang === 'id' ? 'id' : 'en';

    document.querySelectorAll('[data-i18n]').forEach((el) => {
      const key = el.getAttribute('data-i18n');
      if (Object.prototype.hasOwnProperty.call(dict, key)) el.textContent = dict[key];
    });
    document.querySelectorAll('[data-i18n-placeholder]').forEach((el) => {
      const key = el.getAttribute('data-i18n-placeholder');
      if (Object.prototype.hasOwnProperty.call(dict, key)) el.setAttribute('placeholder', dict[key]);
    });
    document.querySelectorAll('[data-i18n-aria]').forEach((el) => {
      const key = el.getAttribute('data-i18n-aria');
      if (Object.prototype.hasOwnProperty.call(dict, key)) el.setAttribute('aria-label', dict[key]);
    });

    if (pageTitle) pageTitle.textContent = dict.pageTitle;
    if (metaDescription) metaDescription.setAttribute('content', dict.metaDescription);
    const ogTitle = document.querySelector('meta[property="og:title"]');
    const ogDesc = document.querySelector('meta[property="og:description"]');
    if (ogTitle) ogTitle.setAttribute('content', dict.pageTitle);
    if (ogDesc) ogDesc.setAttribute('content', dict.metaDescription);

    if (currLang) currLang.textContent = LANG_LABELS[lang] || LANG_NAMES[lang];
    if (langSearch) langSearch.setAttribute('placeholder', ui.langSearch);
    if (langBtn) langBtn.setAttribute('aria-label', ui.langChange);
    if (langSearch) langSearch.setAttribute('aria-label', ui.langSearch);
    const langList = document.getElementById('langList');
    if (langList) langList.setAttribute('aria-label', ui.langList);
    if (langNotFound) langNotFound.textContent = dict.lang_not_found;

    langItems.forEach((item) => {
      const active = item.getAttribute('data-lang') === lang;
      item.classList.toggle('active', active);
      item.setAttribute('aria-selected', String(active));
    });

    updateThemeButton();
    updateMobileButton();
    if (persist) storage.set('lang', lang);
  }

  /* ------------------------------------------------------------------ *
   *  Theme handling
   * ------------------------------------------------------------------ */
  function updateThemeButton() {
    if (!themeToggle) return;
    const dark = html.classList.contains('dark');
    const ui = UI_TEXT[currentLang] || UI_TEXT.en;
    const label = dark ? ui.themeToLight : ui.themeToDark;
    themeToggle.setAttribute('aria-label', label);
    themeToggle.setAttribute('title', label);
    themeToggle.setAttribute('aria-pressed', String(dark));
  }

  if (themeToggle) {
    themeToggle.addEventListener('click', () => {
      const dark = html.classList.toggle('dark');
      storage.set('theme', dark ? 'dark' : 'light');
      updateThemeButton();
    });
  }

  const systemDark = window.matchMedia ? window.matchMedia('(prefers-color-scheme: dark)') : null;
  if (systemDark && typeof systemDark.addEventListener === 'function') {
    systemDark.addEventListener('change', (event) => {
      if (!storage.get('theme')) {
        html.classList.toggle('dark', event.matches);
        updateThemeButton();
      }
    });
  }

  /* ------------------------------------------------------------------ *
   *  Language dropdown
   * ------------------------------------------------------------------ */
  function filterLanguages(query) {
    const q = (query || '').trim().toLowerCase();
    let visible = 0;
    langItems.forEach((item) => {
      const lang = item.getAttribute('data-lang');
      const haystack = [LANG_NAMES[lang], LANG_EN_NAMES[lang], lang, item.textContent].join(' ').toLowerCase();
      const match = !q || haystack.includes(q);
      item.hidden = !match;
      if (match) visible += 1;
    });
    if (langNotFound) langNotFound.hidden = visible !== 0;
  }

  function openLangDropdown() {
    if (!langDropdown || !langBtn) return;
    langDropdown.classList.add('open');
    langBtn.classList.add('active');
    langBtn.setAttribute('aria-expanded', 'true');
    if (langSearch) {
      langSearch.value = '';
      filterLanguages('');
    }
    if (langSearch && window.matchMedia && window.matchMedia('(pointer: fine)').matches) {
      window.setTimeout(() => langSearch.focus(), 40);
    }
  }

  function closeLangDropdown(returnFocus) {
    if (!langDropdown || !langBtn) return;
    if (!langDropdown.classList.contains('open')) return;
    langDropdown.classList.remove('open');
    langBtn.classList.remove('active');
    langBtn.setAttribute('aria-expanded', 'false');
    if (returnFocus) langBtn.focus();
  }

  if (langBtn && langDropdown) {
    langBtn.addEventListener('click', () => {
      if (langDropdown.classList.contains('open')) closeLangDropdown();
      else openLangDropdown();
    });

    langItems.forEach((item) => {
      const choose = () => {
        applyLanguage(item.getAttribute('data-lang'), true);
        closeLangDropdown();
      };
      item.addEventListener('click', choose);
      item.addEventListener('keydown', (event) => {
        if (event.key === 'Enter' || event.key === ' ') {
          event.preventDefault();
          choose();
        }
      });
    });

    if (langSearch) {
      langSearch.addEventListener('input', () => filterLanguages(langSearch.value));
      langSearch.addEventListener('keydown', (event) => {
        if (event.key === 'Enter') {
          const first = langItems.find((item) => !item.hidden);
          if (first) {
            event.preventDefault();
            applyLanguage(first.getAttribute('data-lang'), true);
            closeLangDropdown();
          }
        }
      });
    }
  }

  /* ------------------------------------------------------------------ *
   *  Mobile menu
   * ------------------------------------------------------------------ */
  const MENU_ICON = '<svg class="app-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M4 6h16M4 12h16M4 18h16"/></svg>';
  const CLOSE_ICON = '<svg class="app-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M18 6 6 18M6 6l12 12"/></svg>';

  function isMobileMenuOpen() {
    return !!(mobileMenu && mobileMenu.classList.contains('open'));
  }

  function updateMobileButton() {
    if (!mobileToggle) return;
    const open = isMobileMenuOpen();
    const ui = UI_TEXT[currentLang] || UI_TEXT.en;
    const label = open ? ui.menuClose : ui.menuOpen;
    mobileToggle.setAttribute('aria-label', label);
    mobileToggle.setAttribute('aria-expanded', String(open));
    mobileToggle.innerHTML = open ? CLOSE_ICON : MENU_ICON;
  }

  function openMobileMenu() {
    if (!mobileMenu) return;
    closeLangDropdown();
    mobileMenu.classList.add('open');
    updateMobileButton();
  }

  function closeMobileMenu() {
    if (!mobileMenu) return;
    mobileMenu.classList.remove('open');
    updateMobileButton();
  }

  if (mobileToggle && mobileMenu) {
    mobileToggle.addEventListener('click', () => {
      if (isMobileMenuOpen()) closeMobileMenu();
      else openMobileMenu();
    });

    mobileMenu.querySelectorAll('a').forEach((link) => {
      link.addEventListener('click', closeMobileMenu);
    });
  }

  /* ------------------------------------------------------------------ *
   *  Global outside-click + Escape handling
   * ------------------------------------------------------------------ */
  document.addEventListener('click', (event) => {
    if (langSwitcher && !langSwitcher.contains(event.target)) closeLangDropdown();
    if (isMobileMenuOpen() && mobileMenu && !mobileMenu.contains(event.target) && !(mobileToggle && mobileToggle.contains(event.target))) {
      closeMobileMenu();
    }
  });

  document.addEventListener('keydown', (event) => {
    if (event.key !== 'Escape') return;
    if (langDropdown && langDropdown.classList.contains('open')) closeLangDropdown(true);
    if (isMobileMenuOpen()) {
      closeMobileMenu();
      if (mobileToggle) mobileToggle.focus();
    }
  });

  if (window.matchMedia) {
    const desktopQuery = window.matchMedia('(min-width: 921px)');
    const handleDesktop = (event) => { if (event.matches) closeMobileMenu(); };
    if (typeof desktopQuery.addEventListener === 'function') desktopQuery.addEventListener('change', handleDesktop);
    else if (typeof desktopQuery.addListener === 'function') desktopQuery.addListener(handleDesktop);
  }

  /* ------------------------------------------------------------------ *
   *  Navbar scroll shadow
   * ------------------------------------------------------------------ */
  if (navbar) {
    const updateNavbar = () => navbar.classList.toggle('scrolled', window.scrollY > 8);
    updateNavbar();
    window.addEventListener('scroll', updateNavbar, { passive: true });
  }

  /* ------------------------------------------------------------------ *
   *  Init
   * ------------------------------------------------------------------ */
  applyLanguage(detectLanguage(), false);
})();
