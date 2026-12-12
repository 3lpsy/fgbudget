// The page's only script tag points here: the server's policy forbids inline script.
import('/fgbudget.js').then(module => module.default()).catch(() => {
  const message = document.createElement('p');
  message.textContent = 'fgbudget could not load. Reload this page to try again.';
  document.getElementById('main').replaceChildren(message);
});
