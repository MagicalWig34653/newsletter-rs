// Darstellung vor dem ersten Zeichnen setzen (System, Hell, Dunkel), damit nichts aufblitzt.
(function () {
  var w = 'system';
  try { w = localStorage.getItem('nl-darstellung') || 'system'; } catch (e) {}
  var dunkel = w === 'dunkel' || (w === 'system' && matchMedia('(prefers-color-scheme: dark)').matches);
  document.documentElement.classList.toggle('dark', dunkel);
})();
