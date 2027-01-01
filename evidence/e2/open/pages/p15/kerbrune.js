const $ = (s, c = document) => c.querySelector(s)
const $$ = (s, c = document) => [...c.querySelectorAll(s)]
const euros = (n) => n.toFixed(2).replace('.', ',') + ' €'
const panier = new Map()

document.documentElement.classList.remove('is-loading')

// filtres
$$('.k-chip').forEach((chip) => chip.addEventListener('click', () => {
  $$('.k-chip').forEach((c) => c.classList.toggle('is-on', c === chip))
  const f = chip.dataset.f
  $$('.k-card').forEach((c) => c.classList.toggle('is-off', f !== 'tout' && !c.dataset.t.split(' ').includes(f)))
}))

// panier
function dessine () {
  let n = 0; let total = 0
  const box = $('.js-lines')
  box.innerHTML = ''
  panier.forEach((l, nom) => {
    n += l.q; total += l.q * l.p
    const d = document.createElement('div')
    d.className = 'k-line'
    d.innerHTML = `<span class="k-line__n">${nom}</span><span class="k-qty"><i data-d="-1">−</i><span>${l.q}</span><i data-d="1">+</i></span><b>${euros(l.q * l.p)}</b>`
    $$('i', d).forEach((i) => i.addEventListener('click', () => { l.q += +i.dataset.d; if (l.q < 1) panier.delete(nom); dessine() }))
    box.append(d)
  })
  if (!n) box.innerHTML = '<p class="k-empty">Votre panier est vide pour l’instant.</p>'
  $('.js-n').textContent = n
  $('.js-total').textContent = euros(total)
}
const ouvre = (o) => $('.js-drawer').classList.toggle('is-open', o)
$$('.js-add').forEach((b) => b.addEventListener('click', () => {
  const c = b.closest('.k-card'); const nom = $('h2', c).textContent
  const l = panier.get(nom) || { q: 0, p: +c.dataset.p }
  l.q++; panier.set(nom, l)
  dessine(); ouvre(true)
}))
$('.js-cart').addEventListener('click', () => ouvre(true))
$('.js-close').addEventListener('click', () => ouvre(false))

// lettre
$('.js-news').addEventListener('submit', (e) => {
  e.preventDefault()
  const f = e.target
  if (!f.email.value.includes('@')) { f.email.value = ''; f.email.placeholder = 'Adresse incomplète ?'; return }
  setTimeout(() => { f.outerHTML = '<p style="margin-top:18px"><b>Merci, à la prochaine marée.</b></p>' }, 600)
})
