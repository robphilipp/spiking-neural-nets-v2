# Rings: waves that go round

Columns of neurons sit on a ring, and each column excites the next. A few pulses into one neuron can start a wave that keeps
going round. Each project changes one thing about the ring and asks what that does to the waves.

1. [ring](../ring/network.boo): the basic ring, with examples of each kind of input file.
2. [ring-even-spaced](../ring-even-spaced/network.boo): 25 neurons in five evenly spaced columns, where one wave goes round for good.
3. [ring-jitter](../ring-jitter/docs/notes.md): neurons moved at random. Small shifts only move spike times; larger ones can
   break one wave into many.
4. [ring-realistic](../ring-realistic/docs/notes.md): more realistic neurons and learning. The ring no longer breaks, and an
   even ring can hold any number of waves from one to eight.
5. [ring-inhibition](../ring-inhibition/docs/notes.md): inhibition makes waves push on each other and limits how many fit.
6. [ring-balance](../ring-balance/docs/notes.md): inhibition that learns, so the ring settles on its own number of waves.

Each of the last three uses the networks or scripts of the ones before it, so they need to stay side by side in this folder.
