"""Orca speech server that records instead of speaking.

Orca loads this through its own speechServerFactory setting. It sits where the
Speech Dispatcher client normally sits, so it receives the final strings Orca
would send to the synthesizer. Each call is one JSON line in $HEAR_LOG.
"""
import json
import os
import time

from gi.repository import GLib
from orca import speechserver

_out = open(os.environ["HEAR_LOG"], "a", buffering=1, encoding="utf-8")


def _write(kind, text=""):
    _out.write(json.dumps({"t": time.time(), "kind": kind, "text": str(text)},
                          ensure_ascii=False) + "\n")


class SpeechServer(speechserver.SpeechServer):
    _instance = None

    @staticmethod
    def getFactoryName():
        return "hear"

    @staticmethod
    def getSpeechServers():
        return [SpeechServer.getSpeechServer()]

    @staticmethod
    def getSpeechServer(info=None):
        if SpeechServer._instance is None:
            SpeechServer._instance = SpeechServer()
        return SpeechServer._instance

    @staticmethod
    def shutdownActiveServers():
        SpeechServer._instance = None

    def getInfo(self):
        return ["hear", "default"]

    def getVoiceFamilies(self):
        return []

    def speak(self, text=None, acss=None, interrupt=True):
        if isinstance(text, str) and text.strip():
            _write("say", text)

    def speakCharacter(self, character, acss=None):
        _write("char", character)

    def speakKeyEvent(self, event, acss=None):
        _write("key", f"{event.getKeyName()} {event.getLockingStateString() or ''}".strip())

    def sayAll(self, utteranceIterator, progressCallback):
        # Each chunk is reported as spoken to its end, at once.
        def step():
            try:
                context, _acss = next(utteranceIterator)
            except StopIteration:
                return False
            if context.utterance.strip():
                _write("say", context.utterance)
            context.currentOffset = context.endOffset
            context.currentEndOffset = None
            progressCallback(context.copy(), speechserver.SayAllContext.COMPLETED)
            GLib.idle_add(step)
            return False
        GLib.idle_add(step)

    def stop(self):
        _write("stop")

    def shutdown(self):
        pass

    def reset(self, text=None, acss=None):
        pass

    def updateCapitalizationStyle(self):
        pass

    def updatePunctuationLevel(self):
        pass

    def getLanguage(self):
        return "en"

    def setLanguage(self, language, dialect):
        pass

    def shouldChangeVoiceForLanguage(self, language, dialect=""):
        return False

    def getVoiceFamiliesForLanguage(self, language, dialect, maximum=None):
        return []

    def getOutputModule(self):
        return "hear"

    def setOutputModule(self, module):
        pass
