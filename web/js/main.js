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

      nav_download: 'Downloads',
      nav_community: 'Community',
      nav_contact: 'Contact',
      download: 'Download',
      lang_not_found: 'No languages found.',

      hero_h1_1: 'Turn any song into chords.',
      hero_h1_2: 'On-device, private, offline.',
      hero_subtitle: 'Open source chord detection for Android. No upload, no account, no internet permission.',

      stat_latest: 'Latest Release',
      stat_ondevice: 'On-device',
      stat_ads: 'Ads or Trackers',
      stat_internet: 'Internet Permission',

      features_title: 'Features',
      features_subtitle: 'Everything you need to turn audio into playable chords, right on your phone.',
      f1_title: 'Chord Detection',
      f1_text: 'Pick an audio file and get a timestamped chord chart with guitar diagrams, automatically.',
      f2_title: 'Private by Design',
      f2_text: 'ChromaChord has no INTERNET permission. Your audio never leaves your device.',
      f3_title: 'No Internet Required',
      f3_text: 'Analysis, playback, and the tuner all work completely offline.',
      f4_title: 'Practice Tools',
      f4_text: 'Transpose, capo, chord simplification, loop any range, slow down playback, preview chords, and tune with the built-in chromatic tuner.',

      how_title: 'How It Works',
      how_subtitle: 'Zero configuration. Just pick a song and start playing.',
      step1_title: 'Install & Open',
      step1_text: 'Download the APK on your Android phone. No account, no login, no servers.',
      step2_title: 'Pick Audio',
      step2_text: 'Choose a song from your phone through the system file picker. MP3, WAV, M4A, and more.',
      step3_title: 'Follow & Play',
      step3_text: 'Watch the active chord and diagram update as the song plays. Tap any chord to jump there, loop a range, or strum a quick preview.',

      partners_title: 'Built With',
      partners_subtitle: "Open source tools and models behind ChromaChord's on-device chord engine.",
      partners_type: 'On-device engine',
      partners_cta_title: 'Open Source',
      partners_cta_text: 'Inspect the code, report an issue, or follow development on GitHub.',
      partners_cta_link: 'Explore on GitHub →',

      community_title: 'Community',
      community_subtitle: 'Get in touch with the developer and follow the project.',
      community_card1: 'Project',
      social_releases: 'Releases',
      social_issues: 'Issue Tracker',
      social_readme: 'Documentation',
      community_card2: 'Get Help',
      community_help_text: 'Quick links to get the most out of ChromaChord.',
      link_features: 'Features',
      link_how: 'How It Works',
      link_faq: 'FAQ',
      link_releases: 'Release Notes',
      link_report_bug: 'Report a Bug',
      link_privacy: 'Privacy Policy',

      hood_title: 'Under the Hood',
      hood_subtitle: 'Open source, auditable, and built with proven on-device tools.',
      hood1_title: 'Deterministic chord engine: CQT, Viterbi decoding, and runtime guitar voicings.',
      read_source: 'View source →',
      hood2_title: 'Chord recognition model from the open lv-chordia release, running on ONNX Runtime.',
      read_model: 'View model →',
      hood3_source: 'Privacy',
      hood3_title: 'No INTERNET permission, no analytics, no accounts. Audio is processed in memory.',
      read_policy: 'Read policy →',
      hood4_source: 'Tests',
      hood4_title: '114 Kotlin tests and 156 Rust tests cover analysis, editing, playback, and the tuner.',
      read_tests: 'View tests →',
      hood5_source: 'Interface',
      hood5_title: 'Material 3 UI with chord cards, stage-based progress, and a synthesized chord preview.',
      read_ui: 'View app →',
      hood6_source: 'Releases',
      hood6_title: 'Signed arm64 APK, Play Store bundle, and R8 mapping are published with every release.',
      read_releases: 'View releases →',

      demo_badge: 'Live chord preview',
      demo_title: 'Hear the chord before you play it.',
      demo_text: 'Tap a chord to strum a short preview. The same feature lives on the chord card and every chord row in the app.',
      demo_hint: 'Plays in your browser. No audio leaves your device.',
      demo_mini_sub: 'Chord preview',

      faq_title: 'Frequently Asked Questions',
      q1: 'Is it really free?',
      a1: 'Yes. ChromaChord is free and open source. There are no ads, no subscriptions, and no tracking.',
      q2: 'Does it work over the internet?',
      a2: 'No. ChromaChord is completely offline. The release APK does not even request the INTERNET permission.',
      q3: 'Is my audio uploaded anywhere?',
      a3: 'Never. Songs are decoded and analyzed in memory on your device. Only the chord chart is saved; your audio file stays where it is.',
      q4: 'Where do my songs go?',
      a4: 'ChromaChord never moves or copies your audio. You pick a file where it already lives, and the app saves only the chord chart in its local library.',
      q5: 'Which platforms are supported?',
      a5: 'Android 11 and newer on arm64-v8a phones. The app is built with Kotlin, Jetpack Compose, and a Rust engine, without proprietary services.',
      q6: 'Do I need to create an account?',
      a6: 'No. There is no account or login. Download the APK, pick a song, and start playing.',

      contact_title: 'Contact Us',
      contact_subtitle: 'Get in touch with the developer or the community.',
      contact1_title: 'Report a Bug',
      contact1_text: 'Found an issue? Please report it on the GitHub Issues page so it can be tracked and fixed.',
      contact1_link: 'Open GitHub Issues →',
      contact2_title: 'Browse the Source',
      contact2_text: 'Read the Rust engine, Android app, and design notes in the public repository.',
      contact2_link: 'Open GitHub Repository →',

      footer_desc: 'Turn audio into chords without internet. Open source, on-device, and free.',
      footer_col_product: 'Product',
      footer_releases: 'Releases',
      footer_source: 'Source Code',
      footer_col_community: 'Community',
      footer_feature: 'Feature Request',
      footer_col_legal: 'Legal',
      footer_data_safety: 'Data Safety',
      footer_licenses: 'Third-party Licenses',
      footer_copy: '© 2026 ChromaChord. Built with Rust, Kotlin, and Jetpack Compose.',
      footer_attr_prefix: 'Design inspired by',
    },
    id: {
      pageTitle: 'ChromaChord: Ubah lagu apa pun menjadi akor',
      metaDescription: 'ChromaChord mengubah audio menjadi bagan akor sepenuhnya di perangkat. Gratis, open source, offline, tanpa izin internet.',

      nav_download: 'Unduhan',
      nav_community: 'Komunitas',
      nav_contact: 'Kontak',
      download: 'Unduh',
      lang_not_found: 'Bahasa tidak ditemukan.',

      hero_h1_1: 'Ubah lagu apa pun menjadi akor.',
      hero_h1_2: 'Di perangkat, privat, offline.',
      hero_subtitle: 'Deteksi akor open source untuk Android. Tanpa unggah, tanpa akun, tanpa izin internet.',

      stat_latest: 'Rilis Terbaru',
      stat_ondevice: 'Di Perangkat',
      stat_ads: 'Iklan atau Pelacak',
      stat_internet: 'Izin Internet',

      features_title: 'Fitur',
      features_subtitle: 'Semua yang kamu butuhkan untuk mengubah audio menjadi akor yang bisa dimainkan, langsung di ponselmu.',
      f1_title: 'Deteksi Akor',
      f1_text: 'Pilih berkas audio dan dapatkan bagan akor berstempel waktu lengkap dengan diagram gitar, secara otomatis.',
      f2_title: 'Privat Sejak Dirancang',
      f2_text: 'ChromaChord tidak memiliki izin INTERNET. Audiomu tidak pernah meninggalkan perangkatmu.',
      f3_title: 'Tanpa Koneksi Internet',
      f3_text: 'Analisis, pemutaran, dan tuner semuanya bekerja sepenuhnya offline.',
      f4_title: 'Alat Latihan',
      f4_text: 'Transpose, capo, penyederhanaan akor, ulangi rentang mana pun, perlambat pemutaran, pratinjau akor, dan stem dengan tuner kromatis bawaan.',

      how_title: 'Cara Kerjanya',
      how_subtitle: 'Tanpa konfigurasi. Cukup pilih lagu dan mulai bermain.',
      step1_title: 'Pasang & Buka',
      step1_text: 'Unduh APK di ponsel Androidmu. Tanpa akun, tanpa login, tanpa server.',
      step2_title: 'Pilih Audio',
      step2_text: 'Pilih lagu dari ponselmu melalui pemilih berkas sistem. MP3, WAV, M4A, dan lainnya.',
      step3_title: 'Ikuti & Mainkan',
      step3_text: 'Lihat akor aktif dan diagramnya berganti saat lagu diputar. Ketuk akor mana pun untuk melompat ke sana, ulangi rentang, atau petik pratinjau singkat.',

      partners_title: 'Dibangun Dengan',
      partners_subtitle: 'Perangkat dan model open source di balik mesin akor di perangkat ChromaChord.',
      partners_type: 'Mesin di perangkat',
      partners_cta_title: 'Open Source',
      partners_cta_text: 'Periksa kode, laporkan masalah, atau ikuti pengembangannya di GitHub.',
      partners_cta_link: 'Jelajahi di GitHub →',

      community_title: 'Komunitas',
      community_subtitle: 'Hubungi pengembang dan ikuti perkembangan proyek.',
      community_card1: 'Proyek',
      social_releases: 'Rilis',
      social_issues: 'Pelacak Masalah',
      social_readme: 'Dokumentasi',
      community_card2: 'Dapatkan Bantuan',
      community_help_text: 'Tautan cepat untuk memanfaatkan ChromaChord semaksimal mungkin.',
      link_features: 'Fitur',
      link_how: 'Cara Kerjanya',
      link_faq: 'FAQ',
      link_releases: 'Catatan Rilis',
      link_report_bug: 'Laporkan Bug',
      link_privacy: 'Kebijakan Privasi',

      hood_title: 'Di Balik Layar',
      hood_subtitle: 'Open source, dapat diaudit, dan dibangun dengan perangkat di perangkat yang teruji.',
      hood1_title: 'Mesin akor deterministik: CQT, decoding Viterbi, dan voicing gitar saat runtime.',
      read_source: 'Lihat sumber →',
      hood2_title: 'Model pengenalan akor dari rilis terbuka lv-chordia, berjalan di ONNX Runtime.',
      read_model: 'Lihat model →',
      hood3_source: 'Privasi',
      hood3_title: 'Tanpa izin INTERNET, tanpa analitik, tanpa akun. Audio diproses di memori.',
      read_policy: 'Baca kebijakan →',
      hood4_source: 'Pengujian',
      hood4_title: '114 pengujian Kotlin dan 156 pengujian Rust mencakup analisis, penyuntingan, pemutaran, dan tuner.',
      read_tests: 'Lihat pengujian →',
      hood5_source: 'Antarmuka',
      hood5_title: 'UI Material 3 dengan kartu akor, progres berbasis tahap, dan pratinjau akor tersintesis.',
      read_ui: 'Lihat aplikasi →',
      hood6_source: 'Rilis',
      hood6_title: 'APK arm64 bertanda tangan, bundel Play Store, dan pemetaan R8 diterbitkan di setiap rilis.',
      read_releases: 'Lihat rilis →',

      demo_badge: 'Pratinjau akor langsung',
      demo_title: 'Dengar akornya sebelum kamu memainkannya.',
      demo_text: 'Ketuk akor untuk memetik pratinjau singkat. Fitur yang sama ada di kartu akor dan setiap baris akor di aplikasi.',
      demo_hint: 'Diputar di perambanmu. Tidak ada audio yang meninggalkan perangkatmu.',
      demo_mini_sub: 'Pratinjau akor',

      faq_title: 'Pertanyaan yang Sering Diajukan',
      q1: 'Apakah benar-benar gratis?',
      a1: 'Ya. ChromaChord gratis dan open source. Tidak ada iklan, langganan, maupun pelacakan.',
      q2: 'Apakah bisa berjalan lewat internet?',
      a2: 'Tidak. ChromaChord sepenuhnya offline. APK rilisnya bahkan tidak meminta izin INTERNET.',
      q3: 'Apakah audioku diunggah ke suatu tempat?',
      a3: 'Tidak pernah. Lagu didekode dan dianalisis di memori perangkatmu. Hanya bagan akor yang disimpan; berkas audiomu tetap di tempatnya.',
      q4: 'Ke mana lagu-laguku pergi?',
      a4: 'ChromaChord tidak pernah memindahkan atau menyalin audiomu. Kamu memilih berkas di lokasi aslinya, dan aplikasi hanya menyimpan bagan akor di pustaka lokalnya.',
      q5: 'Platform apa saja yang didukung?',
      a5: 'Android 11 ke atas pada ponsel arm64-v8a. Aplikasi dibangun dengan Kotlin, Jetpack Compose, dan mesin Rust, tanpa layanan proprietary.',
      q6: 'Apakah perlu membuat akun?',
      a6: 'Tidak. Tidak ada akun atau login. Unduh APK, pilih lagu, dan mulai bermain.',

      contact_title: 'Hubungi Kami',
      contact_subtitle: 'Hubungi pengembang atau komunitas.',
      contact1_title: 'Laporkan Bug',
      contact1_text: 'Menemukan masalah? Laporkan di halaman GitHub Issues agar dapat dilacak dan diperbaiki.',
      contact1_link: 'Buka GitHub Issues →',
      contact2_title: 'Jelajahi Sumber',
      contact2_text: 'Baca mesin Rust, aplikasi Android, dan catatan desain di repositori publik.',
      contact2_link: 'Buka Repositori GitHub →',

      footer_desc: 'Ubah audio menjadi akor tanpa internet. Open source, di perangkat, dan gratis.',
      footer_col_product: 'Produk',
      footer_releases: 'Rilis',
      footer_source: 'Kode Sumber',
      footer_col_community: 'Komunitas',
      footer_feature: 'Usulan Fitur',
      footer_col_legal: 'Legal',
      footer_data_safety: 'Keamanan Data',
      footer_licenses: 'Lisensi Pihak Ketiga',
      footer_copy: '© 2026 ChromaChord. Dibangun dengan Rust, Kotlin, dan Jetpack Compose.',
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
   *  Live chord preview (Web Audio + SVG diagrams)
   * ------------------------------------------------------------------ */
  const CHORDS = {
    C: {
      notes: [261.63, 329.63, 392.0, 523.25],
      main: { base: 1, frets: [-1, 3, 2, 0, 1, 0] },
      alt: { base: 8, frets: [8, 10, 10, 9, 8, 8] },
    },
    G: {
      notes: [196.0, 246.94, 293.66, 392.0],
      main: { base: 1, frets: [3, 2, 0, 0, 0, 3] },
      alt: { base: 3, frets: [3, 5, 5, 4, 3, 3] },
    },
    Am: {
      notes: [220.0, 261.63, 329.63, 440.0],
      main: { base: 1, frets: [-1, 0, 2, 2, 1, 0] },
      alt: { base: 5, frets: [5, 7, 7, 5, 5, 5] },
    },
    F: {
      notes: [174.61, 220.0, 261.63, 349.23],
      main: { base: 1, frets: [-1, -1, 3, 2, 1, 1] },
      alt: { base: 1, frets: [1, 3, 3, 2, 1, 1] },
    },
  };

  const demoButtons = Array.from(document.querySelectorAll('.demo-chord-btn'));
  const demoActiveChord = document.getElementById('demoActiveChord');
  const demoDiagram1 = document.getElementById('demoDiagram1');
  const demoDiagram2 = document.getElementById('demoDiagram2');
  const demoEq = document.getElementById('demoEq');

  function diagramMarkup(frets, base) {
    const x0 = 22;
    const dx = 20;
    const y0 = 30;
    const dy = 23;
    const w = 100;
    const h = 115;
    let s = '<g fill="none" stroke="currentColor" stroke-linecap="round">';

    for (let i = 0; i < 6; i += 1) {
      s += `<line x1="${x0 + i * dx}" y1="${y0}" x2="${x0 + i * dx}" y2="${y0 + h}" stroke-width="1.4" opacity=".55"/>`;
    }
    for (let j = 0; j < 6; j += 1) {
      if (j === 0) {
        s += `<line x1="${x0}" y1="${y0 + j * dy}" x2="${x0 + w}" y2="${y0 + j * dy}" stroke-width="3" opacity=".85"/>`;
      } else {
        s += `<line x1="${x0}" y1="${y0 + j * dy}" x2="${x0 + w}" y2="${y0 + j * dy}" stroke-width="1.3" opacity=".5"/>`;
      }
    }
    s += '</g>';

    if (base > 1) {
      s += `<text x="3" y="${y0 + 15}" fill="currentColor" opacity=".7" font-size="12" font-weight="600" font-family="Inter, sans-serif">${base}fr</text>`;
    }

    for (let si = 0; si < 6; si += 1) {
      const f = frets[si];
      const cx = x0 + si * dx;
      if (f === 0) {
        s += `<circle cx="${cx}" cy="13" r="4.4" fill="none" stroke="currentColor" stroke-width="1.7" opacity=".8"/>`;
      } else if (f === -1) {
        s += `<path d="M${cx - 4} 9 L${cx + 4} 17 M${cx + 4} 9 L${cx - 4} 17" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" opacity=".7"/>`;
      } else {
        const fy = y0 + (f - base + 0.5) * dy;
        s += `<circle cx="${cx}" cy="${fy}" r="6" fill="var(--accent-primary)" stroke="none"/>`;
      }
    }
    return s;
  }

  let audioCtx = null;

  function getAudioContext() {
    const Ctor = window.AudioContext || window.webkitAudioContext;
    if (!Ctor) return null;
    if (!audioCtx) audioCtx = new Ctor();
    if (audioCtx.state === 'suspended') {
      try { audioCtx.resume(); } catch (_) { /* ignore */ }
    }
    return audioCtx;
  }

  function strumChord(name) {
    const chord = CHORDS[name];
    const ctx = getAudioContext();
    if (!chord || !ctx) return 0;

    const startAt = ctx.currentTime + 0.03;
    const master = ctx.createGain();
    master.gain.value = 0.6;

    // Gentle soft-clip to keep the summed strum warm.
    let output = master;
    if (typeof ctx.createDynamicsCompressor === 'function') {
      const comp = ctx.createDynamicsCompressor();
      comp.threshold.value = -18;
      comp.knee.value = 22;
      comp.ratio.value = 4;
      comp.attack.value = 0.004;
      comp.release.value = 0.22;
      master.connect(comp);
      comp.connect(ctx.destination);
    } else {
      master.connect(ctx.destination);
    }

    const stagger = 0.075;
    const decay = 2.1;
    chord.notes.forEach((freq, index) => {
      const t0 = startAt + index * stagger;
      const voiceGain = ctx.createGain();
      const lowpass = ctx.createBiquadFilter();
      lowpass.type = 'lowpass';
      lowpass.Q.value = 0.9;
      lowpass.frequency.setValueAtTime(3400, t0);
      lowpass.frequency.exponentialRampToValueAtTime(1300, t0 + 1.25);

      lowpass.connect(voiceGain);
      voiceGain.connect(master);

      const osc1 = ctx.createOscillator();
      osc1.type = 'triangle';
      osc1.frequency.setValueAtTime(freq, t0);

      const osc2 = ctx.createOscillator();
      osc2.type = 'sine';
      osc2.frequency.setValueAtTime(freq * 2.004, t0);
      const harmonic = ctx.createGain();
      harmonic.gain.setValueAtTime(0.24, t0);
      harmonic.gain.exponentialRampToValueAtTime(0.04, t0 + decay);

      osc1.connect(lowpass);
      osc2.connect(harmonic);
      harmonic.connect(lowpass);

      voiceGain.gain.setValueAtTime(0.0001, t0);
      voiceGain.gain.exponentialRampToValueAtTime(0.18, t0 + 0.012);
      voiceGain.gain.exponentialRampToValueAtTime(0.055, t0 + 0.4);
      voiceGain.gain.exponentialRampToValueAtTime(0.0001, t0 + decay);

      osc1.start(t0);
      osc2.start(t0);
      osc1.stop(t0 + decay + 0.05);
      osc2.stop(t0 + decay + 0.05);
    });

    return Math.round((chord.notes.length * stagger + 1.1) * 1000);
  }

  let demoResetTimer = null;

  function setActiveDemoChord(name) {
    const chord = CHORDS[name];
    if (!chord) return;
    if (demoActiveChord) demoActiveChord.textContent = name;
    if (demoDiagram1) demoDiagram1.innerHTML = diagramMarkup(chord.main.frets, chord.main.base);
    if (demoDiagram2) demoDiagram2.innerHTML = diagramMarkup(chord.alt.frets, chord.alt.base);
  }

  function highlightDemoButton(button) {
    demoButtons.forEach((btn) => btn.classList.toggle('playing', btn === button));
  }

  demoButtons.forEach((button) => {
    button.addEventListener('click', () => {
      const name = button.getAttribute('data-chord');
      if (!CHORDS[name]) return;

      setActiveDemoChord(name);
      highlightDemoButton(button);
      if (demoEq) demoEq.classList.add('playing');

      const activeMs = strumChord(name) || 1100;

      if (demoResetTimer) window.clearTimeout(demoResetTimer);
      demoResetTimer = window.setTimeout(() => {
        highlightDemoButton(null);
        if (demoEq) demoEq.classList.remove('playing');
      }, activeMs);
    });
  });

  /* ------------------------------------------------------------------ *
   *  Init
   * ------------------------------------------------------------------ */
  setActiveDemoChord('C');
  applyLanguage(detectLanguage(), false);
})();
