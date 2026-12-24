# Le duel : deux grandes cassettes qui portent leur réponse

Après avoir essayé l'interface allégée (ADR-0016), Alexis a choisi l'option C des maquettes pour l'écran de duel, et pour lui seul (24/12/2026) : il veut des cassettes visibles et reconnaissables, avec les boutons dedans.

- **L'écran ne pose qu'une question.** Au-dessus, le numéro du duel. En dessous, deux cassettes et « Pareil » entre elles. Le duel d'essai utilise les mêmes.
- **Chaque cassette porte ses deux gestes** : un clic sur la cassette la fait jouer, le bouton du bas (« A est mieux ») répond. Le bouton est posé par-dessus, un clic dessus ne lance jamais l'écoute.
- **L'état se lit sur la cassette** : étiquette claire, bobines qui tournent et temps avant la bascule pour celle qui joue. Le ruban passe d'une bobine à l'autre au fil des trois passages.
- **Le reste est sous « Autres actions »** : passer, recommencer, arrêter, les touches, la source et le journal. Les alertes (touches prises, pause conseillée, son muet) restent toujours visibles.

## Durée d'un passage

3 s, 5 s, 10 s, 45 s, 2 min, ou une durée au choix de 3 s à 2 min. 20 s disparaît des choix, à la demande d'Alexis ; le défaut devient 10 s.

- **3 s est le minimum** : le moteur met un instant à changer de courbe, et plus court, on entendrait surtout la bascule.
- **À 3 s, l'écart de volume mesuré peut manquer.** On ne mesure rien pendant les 2 s qui suivent une bascule (ADR-0006) : il ne reste qu'une seconde par passage. La compensation du volume, elle, ne change pas.
- **Les échantillons gardent 10 s** : c'est la longueur de leur boucle, et A et B sont ainsi jugés sur la même chose.
