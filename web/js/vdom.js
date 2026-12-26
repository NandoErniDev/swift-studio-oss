/* Swift Studio – tiny virtual DOM, patch function and a vector icon set. */
(function () {
  const SS = (window.SS = window.SS || {});

  function h(tag, cls) {
    return {
      type: 'el',
      tag: tag,
      cls: cls ? cls.split(' ') : [],
      style: {},
      attrs: {},
      handlers: {},
      children: [],
      meta: {}
    };
  }
  function t(value) {
    return { type: 'text', text: String(value) };
  }
  function html(markup) {
    return { type: 'html', html: markup };
  }
  function fragment(children) {
    return { type: 'frag', children: children };
  }

  /* ---------------- icons ---------------- */

  const ICONS = {};

  function icon(paths, filled) {
    if (typeof paths === 'string') paths = [paths];
    return { paths: paths, filled: !!filled };
  }

  function P(d) { return '<path d="' + d + '"/>'; }
  function C(cx, cy, r) { return '<circle cx="' + cx + '" cy="' + cy + '" r="' + r + '"/>'; }
  function L(x1, y1, x2, y2) { return '<line x1="' + x1 + '" y1="' + y1 + '" x2="' + x2 + '" y2="' + y2 + '"/>'; }
  function LS(x1, y1, x2, y2) {
    return '<line x1="' + x1 + '" y1="' + y1 + '" x2="' + x2 + '" y2="' + y2 + '" stroke="currentColor" stroke-width="2.1" stroke-linecap="round"/>';
  }
  function R(x, y, w, hh, r) { return '<rect x="' + x + '" y="' + y + '" width="' + w + '" height="' + hh + '"' + (r ? ' rx="' + r + '"' : '') + '/>'; }
  function POLY(points) { return '<polyline points="' + points + '"/>'; }
  function PGON(points) { return '<polygon points="' + points + '"/>'; }

  const STAR = 'M12 3.6l2.5 5.1 5.6.8-4.1 4 1 5.6-5-2.6-5 2.6 1-5.6-4.1-4 5.6-.8z';
  const HEART = 'M12 20.3S4 15.4 4 9.9A4.4 4.4 0 0 1 12 7a4.4 4.4 0 0 1 8 2.9c0 5.5-8 10.4-8 10.4z';
  const HOUSE = 'M4 10.6 12 4l8 6.6V20a1 1 0 0 1-1 1h-4.5v-6h-5v6H5a1 1 0 0 1-1-1z';
  const PERSON = 'M4.5 20.5a7.5 7.5 0 0 1 15 0';
  const GEAR = 'M12 3.5l1.4 2.1 2.4-.7.5 2.5 2.4.8-1 2.4 1.6 2-1.9 1.7.4 2.5-2.5.3-1.2 2.2-2.3-1-2.1 1.4-1.4-2.1-2.4.7-.5-2.5-2.4-.8 1-2.4-1.6-2 1.9-1.7-.4-2.5 2.5-.3 1.2-2.2 2.3 1z';
  const BELL = 'M6.5 16.5V11a5.5 5.5 0 0 1 11 0v5.5l1.5 1.8H5z';
  const ENVELOPE = R(3, 5.5, 18, 13, 2) + POLY('3.8 7.2 12 13.2 20.2 7.2');
  const CART = 'M3.5 4.5h2l2.2 10.2h10l2.3-6.7H6.3';
  const LOCK = R(5, 10.8, 14, 9.4, 2.2) + 'M8.4 10.8V8.2a3.6 3.6 0 0 1 7.2 0v2.6';
  const EYE = 'M2.8 12S6.5 6.5 12 6.5 21.2 12 21.2 12 17.5 17.5 12 17.5 2.8 12 2.8 12z';
  const CLOUD = 'M7 18.2a4.1 4.1 0 0 1 .2-8.2 5.7 5.7 0 0 1 10.9 1.4 3.5 3.5 0 0 1-.6 6.8z';
  const PIN = 'M12 21s7-6.3 7-11a7 7 0 1 0-14 0c0 4.7 7 11 7 11z';
  const MESSAGE = 'M4 5.5h16v10.2H9.8L4.6 19.6z';
  const PAPERPLANE = 'M21 3.5 3.4 10.6l6.5 2.3 2.2 6.6z';
  const CAMERA = 'M4 8.2h3.2L8.7 6h6.6l1.5 2.2H20v10.3H4z';
  const PHOTO = R(3.5, 5, 17, 14, 2) + C(8.5, 10, 1.7) + POLY('4.6 17.4 10 12.4 13.2 15.4 16 13 19.6 17.4');
  const TRASH = 'M5 7h14M9.5 7V4.8h5V7M7.4 7l.8 12.2h7.6L16.6 7M10.4 10.4v5.6M13.6 10.4v5.6';
  const CARD = R(3, 6, 18, 12, 2.2) + L(3, 10, 21, 10) + L(6.5, 14.5, 10.5, 14.5);
  const BOOKMARK = 'M7 4h10v16.2l-5-4.2-5 4.2z';
  const CALENDAR = R(4, 5.5, 16, 14.5, 2) + L(4, 10, 20, 10) + L(8.5, 3.5, 8.5, 7) + L(15.5, 3.5, 15.5, 7);
  const CLOCK = C(12, 12, 8.2) + POLY('12 7.6 12 12.3 15.6 14.2');
  const BOLT = 'M13.2 3 6.4 13.4h4.9L10.2 21 17.6 10.4h-5z';
  const SUN = C(12, 12, 4.2) + L(12, 2.6, 12, 4.6) + L(12, 19.4, 12, 21.4) + L(2.6, 12, 4.6, 12) + L(19.4, 12, 21.4, 12) + L(5.4, 5.4, 6.8, 6.8) + L(17.2, 17.2, 18.6, 18.6) + L(18.6, 5.4, 17.2, 6.8) + L(6.8, 17.2, 5.4, 18.6);
  const MOON = 'M20.2 14.6A8.6 8.6 0 0 1 9.4 3.8 8.6 8.6 0 1 0 20.2 14.6z';
  const WIFI = 'M3.6 9.2a12.4 12.4 0 0 1 16.8 0M6.4 12.4a8.3 8.3 0 0 1 11.2 0M9.2 15.6a4.2 4.2 0 0 1 5.6 0' + C(12, 18.8, 2.6);
  const CHART = L(5, 19.4, 5, 12.2) + L(10.4, 19.4, 10.4, 7.4) + L(15.8, 19.4, 15.8, 10) + L(21, 19.4, 21, 4.8) + L(3, 19.4, 21.6, 19.4);
  const LIST_BULLET = C(5.2, 7, 1.5) + C(5.2, 12, 1.5) + C(5.2, 17, 1.5) + L(9, 7, 20, 7) + L(9, 12, 20, 12) + L(9, 17, 20, 17);
  const SPARKLES = 'M10 3.4l1.7 4.6 4.6 1.7-4.6 1.7L10 16l-1.7-4.6L3.7 9.7l4.6-1.7zM18 13.6l1 2.6 2.6 1-2.6 1-1 2.6-1-2.6-2.6-1 2.6-1z';
  const GIFT = R(3.6, 9.4, 16.8, 10.8, 1.4) + L(3.6, 13.6, 20.4, 13.6) + L(12, 9.4, 12, 20.2) + 'M12 9.4C9.2 9.4 7.4 8 7.4 6.2A2.4 2.4 0 0 1 12 5.4 2.4 2.4 0 0 1 16.6 6.2c0 1.8-1.8 3.2-4.6 3.2z';
  const BAG = 'M5 8h14l1 12H4z' + 'M8.8 8V6.2a3.2 3.2 0 0 1 6.4 0V8';
  const ARROW_R = L(4, 12, 19.5, 12) + POLY('14 6.5 19.5 12 14 17.5');
  const ARROW_L = L(20, 12, 4.5, 12) + POLY('10 6.5 4.5 12 10 17.5');
  const ARROW_U = L(12, 20, 12, 4.5) + POLY('6.5 10 12 4.5 17.5 10');
  const ARROW_D = L(12, 4, 12, 19.5) + POLY('6.5 14 12 19.5 17.5 14');
  const TRAY = 'M4 13.6h4l1.4 2.2h5.2l1.4-2.2h4' + 'M4 13.6 6.4 5h11.2L20 13.6v5.4H4z';
  const PENCIL = 'M4 20l1-4.2L16 4.8l3.2 3.2L8.2 19z' + L(14.2, 6.6, 17.4, 9.8);
  const LINK = 'M10.2 13.8a4.2 4.2 0 0 0 5.9 0l2.2-2.2a4.2 4.2 0 0 0-5.9-5.9l-1.2 1.2' + 'M13.8 10.2a4.2 4.2 0 0 0-5.9 0l-2.2 2.2a4.2 4.2 0 0 0 5.9 5.9l1.2-1.2';
  const KEY = C(8.2, 15.8, 3.4) + 'M10.6 13.4 18.4 5.6M15.4 8.6l2.2 2.2M17.8 6.2l2.2 2.2';
  const DOLLAR = C(12, 12, 8.4) + 'M12 7v10M14.6 9.6c0-1.5-2.6-1.7-2.6 0s2.6 1.4 2.6 2.9-2.6 1.6-2.6.1';
  const WARNING = 'M12 3.4 21 20H3z' + L(12, 9.4, 12, 14.6) + C(12, 17.4, 0.9);
  const INFO = C(12, 12, 8.4) + L(12, 11, 12, 16.4) + C(12, 8.2, 0.9);
  const QUESTION = C(12, 12, 8.4) + 'M9.4 9.4a2.6 2.6 0 0 1 5.1.5c0 1.8-2.5 2-2.5 3.7' + C(12, 17, 0.9);
  const PLUS = L(12, 5, 12, 19) + L(5, 12, 19, 12);
  const MINUS = L(5, 12, 19, 12);
  const XMARK = L(6, 6, 18, 18) + L(18, 6, 6, 18);
  const CHECK = POLY('5 12.6 9.8 17.4 19 7.4');
  const CHEV_R = POLY('9 5.5 15.5 12 9 18.5');
  const CHEV_L = POLY('15 5.5 8.5 12 15 18.5');
  const CHEV_D = POLY('5.5 9 12 15.5 18.5 9');
  const MAG = C(11, 11, 6.3) + L(15.8, 15.8, 20.4, 20.4);
  const PLAY = PGON('7.5 4.8 19.5 12 7.5 19.2');
  const PAUSE = R(7.5, 5.2, 3.4, 13.6, 1) + R(13.1, 5.2, 3.4, 13.6, 1);
  const ELLIPSIS = C(6, 12, 1.5) + C(12, 12, 1.5) + C(18, 12, 1.5);
  const SLIDERS = L(4, 7, 20, 7) + C(9, 7, 2.4) + L(4, 17, 20, 17) + C(15, 17, 2.4);
  const TEXTFORMAT = L(5, 6, 19, 6) + L(12, 6, 12, 19) + L(8.5, 19, 15.5, 19);
  const FACE = C(12, 12, 8.4) + C(9.2, 10, 0.9) + C(14.8, 10, 0.9) + 'M8.6 14.4a4.2 4.2 0 0 0 6.8 0';
  const WALK = C(13.4, 4.6, 1.9) + 'M11 21l2-5-2.4-3.4 3.2-2.2 2.4 3 2.6 1' + 'M8.6 12.6l1.4-3.2 3-0.4';
  const MAP = 'M3.4 6.4 9 4.2l6 2.2 5.6-2.2v13.4L15 20l-6-2.2-5.6 2.2z' + L(9, 4.2, 9, 17.8) + L(15, 6.4, 15, 20);
  const REFRESH = 'M20 12a8 8 0 1 1-2.6-5.9' + POLY('20.4 4.2 20.4 9.6 15 9.6');
  const PHONE = 'M6.9 3.4c.9 0 1.6.5 2 1.3l1 2.3c.3.8.2 1.6-.4 2.1l-.9.9c.9 1.9 2.5 3.5 4.4 4.4l.9-.9c.6-.6 1.3-.7 2.1-.4l2.3 1c.8.4 1.3 1.1 1.3 2v2.2c0 1.1-.9 2-2 2C10.3 20.3 3.7 13.7 3.7 6.4c0-1.1.9-2 2-2z';
  const FOLDER = 'M3.4 6.6h6l2 2.2h9.2v9.6H3.4z';
  const DOC = 'M6 3.6h8l4 4v12.8H6z' + POLY('14 3.6 14 8 18 8');
  const SHIELD = 'M12 3.4 19.4 6v6.2c0 4.4-3.4 7.2-7.4 8.4-4-1.2-7.4-4-7.4-8.4V6z';
  const EYE_OFF = EYE + L(4, 20, 20, 4);

  const ICON_DEFS = {
    'star': icon([POLY(STAR)]),
    'star.fill': icon([P(STAR)], true),
    'heart': icon([P(HEART)]),
    'heart.fill': icon([P(HEART)], true),
    'house': icon([P(HOUSE)]),
    'house.fill': icon([P(HOUSE)], true),
    'person': icon([C(12, 8.2, 3.6), P(PERSON)]),
    'person.fill': icon([C(12, 8.2, 3.8), P(PERSON)], true),
    'person.crop.circle': icon([C(12, 12, 8.6), C(12, 9.8, 2.6), 'M6.8 18.6a5.6 5.6 0 0 1 10.4 0']),
    'person.crop.circle.fill': icon([C(12, 12, 8.6)], true),
    'gearshape': icon([P(GEAR), C(12, 12, 2.6)]),
    'gearshape.fill': icon([P(GEAR)], true),
    'bell': icon([P(BELL), 'M10 19.6a2.2 2.2 0 0 0 4 0']),
    'bell.fill': icon([P(BELL)], true),
    'envelope': icon([ENVELOPE]),
    'envelope.fill': icon([R(3, 5.5, 18, 13, 2)], true),
    'cart': icon([P(CART), C(9, 19, 1.1), C(17.2, 19, 1.1)]),
    'cart.fill': icon([P(CART), C(9, 19, 1.3), C(17.2, 19, 1.3)], true),
    'creditcard': icon([CARD]),
    'creditcard.fill': icon([R(3, 6, 18, 12, 2.2)], true),
    'chevron.right': icon([CHEV_R]),
    'chevron.left': icon([CHEV_L]),
    'chevron.down': icon([CHEV_D]),
    'chevron.up': icon([POLY('5.5 15 12 8.5 18.5 15')]),
    'checkmark': icon([CHECK]),
    'checkmark.circle': icon([C(12, 12, 8.4), POLY('7.6 12.3 10.8 15.4 16.6 8.8')]),
    'checkmark.circle.fill': icon([C(12, 12, 8.6), POLY('7.6 12.3 10.8 15.4 16.6 8.8')], true),
    'xmark': icon([XMARK]),
    'xmark.circle.fill': icon([C(12, 12, 8.6), L(8.8, 8.8, 15.2, 15.2), L(15.2, 8.8, 8.8, 15.2)], true),
    'plus': icon([PLUS]),
    'plus.circle.fill': icon([C(12, 12, 8.6), PLUS], true),
    'minus': icon([MINUS]),
    'trash': icon([TRASH]),
    'lock': icon([LOCK]),
    'lock.fill': icon([R(5, 10.8, 14, 9.4, 2.2), '<path d="M8.4 10.8V8.2a3.6 3.6 0 0 1 7.2 0v2.6" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/>'], true),
    'eye': icon([EYE, C(12, 12, 3)]),
    'eye.slash': icon([EYE_OFF, C(12, 12, 3)]),
    'play.fill': icon([PLAY], true),
    'pause.fill': icon([PAUSE], true),
    'wifi': icon([WIFI]),
    'battery.100': icon([R(3, 8, 16, 8, 2), R(20, 10.5, 1.6, 3, 0.6)]),
    'bolt.fill': icon([P(BOLT)], true),
    'bolt': icon([P(BOLT)]),
    'sun.max.fill': icon([C(12, 12, 4.4), LS(12, 3, 12, 5.2), LS(12, 18.8, 12, 21), LS(3, 12, 5.2, 12), LS(18.8, 12, 21, 12), LS(5.6, 5.6, 7.1, 7.1), LS(16.9, 16.9, 18.4, 18.4), LS(18.4, 5.6, 16.9, 7.1), LS(7.1, 16.9, 5.6, 18.4)], true),
    'sun.max': icon([SUN]),
    'moon.stars.fill': icon([P(MOON)], true),
    'cloud.sun.fill': icon([C(16.6, 6.6, 2.6), LS(16.6, 1.8, 16.6, 2.9), LS(21.4, 6.6, 20.3, 6.6), LS(19.9, 3.3, 19.1, 4.1), LS(13.3, 3.3, 14.1, 4.1), P(CLOUD)], true),
    'cloud.fill': icon([P(CLOUD)], true),
    'cloud.rain.fill': icon([P(CLOUD), L(8.4, 19, 7.4, 21.4), L(12, 19, 11, 21.4), L(15.6, 19, 14.6, 21.4)], true),
    'location.fill': icon([P(PIN)], true),
    'location': icon([P(PIN), C(12, 10, 2.4)]),
    'calendar': icon([CALENDAR]),
    'clock': icon([CLOCK]),
    'clock.fill': icon([C(12, 12, 8.4)], true),
    'message': icon([P(MESSAGE)]),
    'message.fill': icon([P(MESSAGE)], true),
    'phone.fill': icon([P(PHONE)], true),
    'phone': icon([P(PHONE)]),
    'camera.fill': icon([P(CAMERA)], true),
    'camera': icon([P(CAMERA), C(12, 13.2, 3)]),
    'photo': icon([PHOTO]),
    'photo.fill': icon([R(3.5, 5, 17, 14, 2)], true),
    'bookmark': icon([P(BOOKMARK)]),
    'bookmark.fill': icon([P(BOOKMARK)], true),
    'chart.bar.fill': icon([R(4, 11, 3.6, 9, 1), R(10.2, 6, 3.6, 14, 1), R(16.4, 9, 3.6, 11, 1)], true),
    'chart.bar': icon([CHART]),
    'list.bullet': icon([LIST_BULLET], true),
    'text.alignleft': icon([L(4, 7, 20, 7), L(4, 12, 20, 12), L(4, 17, 14, 17)]),
    'magnifyingglass': icon([MAG]),
    'ellipsis': icon([ELLIPSIS], true),
    'sparkles': icon([P(SPARKLES)]),
    'gift': icon([GIFT]),
    'gift.fill': icon([GIFT]),
    'face.smiling': icon([P(FACE)]),
    'figure.walk': icon([P(WALK)]),
    'bag': icon([P(BAG)]),
    'bag.fill': icon([P(BAG)], true),
    'arrow.right': icon([ARROW_R]),
    'arrow.left': icon([ARROW_L]),
    'arrow.up': icon([ARROW_U]),
    'arrow.down': icon([ARROW_D]),
    'arrow.clockwise': icon([REFRESH]),
    'arrow.up.right': icon([L(6, 18, 18, 6), POLY('10 6 18 6 18 14')]),
    'tray': icon([P(TRAY)]),
    'tray.fill': icon([P(TRAY)], true),
    'square.and.pencil': icon([P(PENCIL)]),
    'link': icon([P(LINK)]),
    'key.fill': icon([P(KEY)], true),
    'dollarsign.circle': icon([P(DOLLAR)]),
    'dollarsign.circle.fill': icon([C(12, 12, 8.6)], true),
    'exclamationmark.triangle': icon([P(WARNING)]),
    'exclamationmark.triangle.fill': icon([P(WARNING)], true),
    'info.circle': icon([P(INFO)]),
    'questionmark.circle': icon([P(QUESTION)]),
    'slider.horizontal.3': icon([P(SLIDERS)]),
    'textformat': icon([P(TEXTFORMAT)]),
    'map': icon([P(MAP)]),
    'map.fill': icon([R(3.4, 5, 17.2, 14.4, 1)], true),
    'paperplane.fill': icon([P(PAPERPLANE)], true),
    'paperplane': icon([P(PAPERPLANE)]),
    'folder': icon([P(FOLDER)]),
    'doc': icon([P(DOC)]),
    'shield': icon([P(SHIELD)]),
    'square.grid.2x2': icon([R(4, 4, 7, 7, 1.4), R(13, 4, 7, 7, 1.4), R(4, 13, 7, 7, 1.4), R(13, 13, 7, 7, 1.4)]),
    'rectangle.stack': icon([R(7, 3.4, 13, 13, 2), R(4, 7, 13, 13, 2)]),
    'swift': icon([POLY('10.4 5 5.4 12 10.4 19'), POLY('13.6 5 18.6 12 13.6 19'), L(8.6, 20.2, 15.4, 20.2)]),
    'circle': icon([C(12, 12, 8)]),
    'circle.fill': icon([C(12, 12, 8.6)], true),
    'square': icon([R(4, 4, 16, 16, 2)]),
    'square.fill': icon([R(4, 4, 16, 16, 2)], true),
    'minus.circle': icon([C(12, 12, 8.4), MINUS]),
    'shield.lefthalf.filled': icon([P(SHIELD)]),
    'hand.thumbsup': icon(['M8 10.4 11.6 3.6a2 2 0 0 1 1.8 2.6l-.8 2.6h5.2a2 2 0 0 1 2 2.4l-1.2 5.4a2 2 0 0 1-2 1.6H8z', L(8, 10.4, 8, 19), L(4, 10.4, 8, 10.4)]),
    'flame.fill': icon(['M12 21c3.6 0 6-2.4 6-5.6 0-3.4-3-5-3-8.4-2 .8-3 2.6-3 4.4 0-1.4-1.4-2.8-2.6-3.4C8.8 10 6 12 6 15.4 6 18.6 8.4 21 12 21z'], true),
    'star.circle.fill': icon([C(12, 12, 8.6)], true)
  };

  const ICON_ALIASES = {
    'house.fill': 'house.fill',
    'gear': 'gearshape',
    'magnifyingglass.circle': 'magnifyingglass'
  };

  function svgIcon(name, opts) {
    opts = opts || {};
    let def = ICON_DEFS[name];
    if (!def) def = ICON_DEFS[ICON_ALIASES[name]];
    const size = opts.size || 17;
    const isEm = typeof size === 'string' && size.indexOf('em') > 0;
    const sizeAttrs = isEm
      ? 'style="display:block;flex:none;width:' + size + ';height:' + size + '"'
      : 'width="' + size + '" height="' + size + '" style="display:block;flex:none"';
    if (!def) {
      const ch = (name || '?').replace(/[^a-z0-9.]/gi, '').charAt(0).toUpperCase() || '?';
      return (
        '<svg viewBox="0 0 24 24" ' + sizeAttrs + ' aria-hidden="true" focusable="false">' +
        '<rect x="3.2" y="3.2" width="17.6" height="17.6" rx="4.4" fill="none" stroke="currentColor" stroke-width="1.5"/>' +
        '<text x="12" y="16.4" text-anchor="middle" font-size="9.5" font-family="-apple-system, system-ui, sans-serif" fill="currentColor">' + ch + '</text>' +
        '</svg>'
      );
    }
    const filled = def.filled || opts.filled;
    const body = def.paths.join('');
    return (
      '<svg viewBox="0 0 24 24" ' + sizeAttrs + ' aria-hidden="true" focusable="false" ' +
      'fill="' + (filled ? 'currentColor' : 'none') + '" ' +
      'stroke="' + (filled ? 'none' : 'currentColor') + '" ' +
      'stroke-width="' + (filled ? '0' : '1.65') + '" stroke-linecap="round" stroke-linejoin="round">' + body + '</svg>'
    );
  }

  /* ---------------- patch ---------------- */

  function setStyle(el, style, prev) {
    const keys = Object.keys(style);
    for (let i = 0; i < keys.length; i++) {
      const k = keys[i];
      const v = style[k];
      if (v === null || v === undefined || v === '') {
        el.style[k] = '';
      } else if (typeof v === 'number') {
        el.style[k] = v + 'px';
      } else {
        el.style[k] = v;
      }
    }
    if (prev) {
      const oldKeys = Object.keys(prev);
      for (let i = 0; i < oldKeys.length; i++) {
        if (!(oldKeys[i] in style)) el.style[oldKeys[i]] = '';
      }
    }
  }

  function applyAttrs(el, vnode) {
    el.className = (vnode.cls || []).join(' ');
    const attrs = vnode.attrs || {};
    const keys = Object.keys(attrs);
    for (let i = 0; i < keys.length; i++) {
      const k = keys[i];
      const v = attrs[k];
      if (v === null || v === undefined || v === false) {
        el.removeAttribute(k);
      } else if (k === 'value') {
        if (el.tagName === 'INPUT' && document.activeElement === el) {
          // keep caret while typing
        } else {
          el.value = v;
        }
      } else {
        el.setAttribute(k, v === true ? '' : v);
      }
    }
    el.handlers = vnode.handlers || {};
    if (!el.__bound) {
      el.__bound = {};
      el.addEventListener('click', function (ev) {
        if (el.handlers && el.handlers.click) {
          ev.stopPropagation();
          el.handlers.click(ev);
        }
      });
      el.addEventListener('input', function (ev) {
        if (el.handlers && el.handlers.input) el.handlers.input(ev);
      });
      el.addEventListener('change', function (ev) {
        if (el.handlers && el.handlers.change) el.handlers.change(ev);
      });
      el.addEventListener('keydown', function (ev) {
        if (el.handlers && el.handlers.keydown) el.handlers.keydown(ev);
      });
    }
    if (vnode.meta && vnode.meta.tab) el.__tab = vnode.meta.tab;
  }

  function mount(vnode) {
    if (vnode.type === 'text') return document.createTextNode(vnode.text);
    if (vnode.type === 'html') {
      const span = document.createElement('span');
      span.className = 'sw-html';
      span.style.display = 'contents';
      span.innerHTML = vnode.html;
      span.__html = vnode.html;
      return span;
    }
    if (vnode.type === 'frag') {
      const frag = document.createDocumentFragment();
      for (let i = 0; i < vnode.children.length; i++) frag.appendChild(mount(vnode.children[i]));
      return frag;
    }
    const el = document.createElement(vnode.tag);
    el.__v = vnode;
    applyAttrs(el, vnode);
    setStyle(el, vnode.style || {}, null);
    el.__style = vnode.style || {};
    if (vnode.html !== undefined) {
      el.innerHTML = vnode.html;
    } else {
      for (let i = 0; i < vnode.children.length; i++) {
        const child = vnode.children[i];
        if (child.type === 'frag') {
          for (let k = 0; k < child.children.length; k++) el.appendChild(mount(child.children[k]));
        } else {
          el.appendChild(mount(child));
        }
      }
    }
    return el;
  }

  function compatible(oldV, newV) {
    if (!oldV || !newV) return false;
    if (oldV.type === 'text' || newV.type === 'text') return false;
    if (oldV.type === 'html' || newV.type === 'html') return oldV.type === newV.type;
    return oldV.tag === newV.tag && oldV.key === newV.key;
  }

  function patchNode(el, vnode) {
    if (vnode.type === 'text') {
      if (el.nodeType === 3) {
        if (el.nodeValue !== vnode.text) el.nodeValue = vnode.text;
      }
      return;
    }
    if (vnode.type === 'html') {
      if (el.__html !== vnode.html) {
        el.__html = vnode.html;
        el.innerHTML = vnode.html;
      }
      return;
    }
    applyAttrs(el, vnode);
    setStyle(el, vnode.style || {}, el.__style || {});
    el.__style = vnode.style || {};
    el.__v = vnode;
    if (vnode.html !== undefined) {
      if (el.__htmlRaw !== vnode.html) {
        el.__htmlRaw = vnode.html;
        el.innerHTML = vnode.html;
      }
      return;
    }
    patchChildren(el, vnode.children);
  }

  function patchChildren(parentEl, children) {
    let index = 0;
    for (let i = 0; i < children.length; i++) {
      const vc = children[i];
      if (vc.type === 'frag') {
        for (let k = 0; k < vc.children.length; k++) {
          index = patchOne(parentEl, index, vc.children[k]);
        }
      } else {
        index = patchOne(parentEl, index, vc);
      }
    }
    while (parentEl.childNodes.length > index) {
      parentEl.removeChild(parentEl.lastChild);
    }
  }

  function patchOne(parentEl, index, vnode) {
    const current = parentEl.childNodes[index];
    if (vnode.type === 'text') {
      if (current && current.nodeType === 3) {
        if (current.nodeValue !== vnode.text) current.nodeValue = vnode.text;
        return index + 1;
      }
      const tn = document.createTextNode(vnode.text);
      parentEl.insertBefore(tn, current || null);
      return index + 1;
    }
    if (vnode.type === 'html') {
      if (current && current.nodeType === 1 && current.classList && current.classList.contains('sw-html')) {
        if (current.__html !== vnode.html) {
          current.__html = vnode.html;
          current.innerHTML = vnode.html;
        }
        return index + 1;
      }
      parentEl.insertBefore(mount(vnode), current || null);
      return index + 1;
    }
    if (vnode.type === 'frag') {
      for (let k = 0; k < vnode.children.length; k++) index = patchOne(parentEl, index, vnode.children[k]);
      return index;
    }
    if (current && current.nodeType === 1 && compatible(current.__v, vnode)) {
      patchNode(current, vnode);
      return index + 1;
    }
    parentEl.insertBefore(mount(vnode), current || null);
    return index + 1;
  }

  SS.vdom = { h: h, t: t, html: html, fragment: fragment, mount: mount, patch: patchNode, icon: svgIcon };
})();
