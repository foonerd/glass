# Recorded forecast answers

Answers of the two forecast services Glass asks, recorded once on 25 December 2026 for three towns (Reykjavik, Kathmandu, Adelaide), and the reading Glass makes of each.

- A file named after a service and a town (`open-meteo-reykjavik-c.json`, `met-norway-adelaide.json`) is that service's answer, its content whole, written without spaces.
- A file ending `.reading.json` is the reading made of an answer.
- `cases.json` lists the cases: the answer, the place and the unit asked for, the moment of the reading, the reader's offset from UTC in minutes, the address the place is asked for at, and the reading expected.

Two readers are held to them: the plugin's (`manager/test/forecastfixtures.test.js`) and the remote display's own (`bins/glass/src/remote/own_forecast.rs`, which reads these files where they lie). Each must make the same reading of the same answer and ask for a place at the same address.

The data are the services' own: weather data by [Open-Meteo](https://open-meteo.com/) and by [MET Norway](https://www.met.no/en), the Norwegian Meteorological Institute, both under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
