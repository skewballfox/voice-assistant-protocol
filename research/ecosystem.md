# The smart home ecosystem

What smart home systems share today, and what that means for VAP. The facts were checked on 2026-12-23, and the user counts again on 2027-01-01.

## Summary

- **Devices are shared fairly well** between systems, through Matter, MQTT and direct bridges.
- **Voice is fragmented.** [Wyoming](wyoming.md) is the nearest thing to a shared standard, but it has little support outside Home Assistant.
- **So VAP must be easy to adopt in steps,** and offer something that the others do not. Otherwise it is only one more protocol to support.

## Popularity

These figures count different things, so they cannot be ranked.

| Platform | Figure |
|---|---|
| Amazon Alexa | [More than 600 million devices sold](https://techcrunch.com/2026/01/12/amazon-says-97-of-its-devices-can-support-alexa) |
| Samsung SmartThings | [470 million registered users](https://news.samsung.com/us/samsung-introduces-smartthings-now-in-new-platform-update-that-brings-more-intuitive-user-experiences) |
| Xiaomi Home | [About 124 million monthly users](https://pokde.net/gadget/smartphone/xiaomi-q3-2026-revenue-results), in September 2026 |
| Home Assistant | [More than 2.7 million households](https://www.home-assistant.io/) |
| Homey | ["Hundreds of thousands" of users](https://www.lg.com/global/newsroom/news/corporate/lg-acquires-athom-to-advance-ai-enabled-intelligent-space-business/), when LG bought its maker |
| Google Home, Apple Home, Tuya, Hubitat | No user count that we could check |

For open projects, GitHub stars give a rough idea: Home Assistant 93,147, Homebridge 25,594, Domoticz 3,860, Gladys 3,299, openHAB add-ons 2,065, ioBroker 1,398, Jeedom 414. Stars are not users.

## Devices

- Of the Home Assistant installations that [share this data](https://analytics.home-assistant.io/), 43% use Matter and 48% use MQTT.
- openHAB can show its devices to other systems [through Matter](https://github.com/openhab/openhab-addons/tree/main/bundles/org.openhab.binding.matter). ioBroker can [connect to Home Assistant](https://github.com/ioBroker/ioBroker.hass).

## Voice

| System | What it supports |
|---|---|
| Home Assistant | Wyoming and ESPHome. 10% of the installations that [share data](https://analytics.home-assistant.io/) use Wyoming |
| ioBroker | [Three satellite protocols](https://github.com/ioBroker/ioBroker.assistant): Hannah, ESPHome, and experimental Wyoming |
| openHAB | Its own voice add-ons. [Its Whisper add-on](https://github.com/openhab/openhab-addons/tree/main/bundles/org.openhab.voice.whisperstt) can also use an OpenAI-compatible service. A code search found no mention of Wyoming |
| Gladys | [A community add-on for Wyoming](https://github.com/guim31/gladys-wyoming), for speech output only |
| OpenVoiceOS | Offers its speech services [through Wyoming](https://github.com/OpenVoiceOS/ovos-wyoming-docker) |

How open Alexa, Google and Apple are to other voice hardware was not checked.

## What this means for VAP

These are our conclusions.

| Finding | Effect on VAP |
|---|---|
| ioBroker supports three protocols for one job | The need is real, but a fourth protocol needs a good reason |
| Speech services already exist, behind two common interfaces: Wyoming and OpenAI's | Adapt them. Do not ask their authors to change |
| Each system models a home differently | Homes, rooms and devices stay out of the core |
| People already own voice hardware | An ESPHome adapter would reach it without new firmware |

**Reasons to choose VAP.** Wyoming does not offer these:

1. Encryption, and proof of identity. Wyoming has neither, [by design](https://github.com/OHF-Voice/wyoming/blob/25b6a6286ab829c2530e7a1ef2bda811ec1c183d/SECURITY.md).
2. Several satellites that hear one person, where one answers and the others can help or take over. Wyoming's README does not cover this. Home Assistant has its own check for repeated wake words, outside the protocol.
3. Audio that survives a poor network, also on small devices.

**The main risk** is that VAP becomes one more protocol that every system must support. So a user should gain something from adding only one part, such as a coordinator that uses the speech services they already have.
