# ADR-0001: no Java virtual machine from elsewhere

Status: accepted, 2026-12-08

## Context

BD-J menus are Java programs. bodyjar must run them on Android, desktop and iOS from one code base.

- libbluray's BD-J support needs `java.lang.SecurityManager`, which JDK 24 removed. JDK 21 and older work, on
  desktop only.
- Android's own runtime cannot run desktop Java bytecode. The only way there is to ship an OpenJDK built for Android.
  One such build crashed on a current phone until the app turned off pointer tagging, and then drew menus
  without text or images. Another is GPL, about 40 MB, and was only tried on an x86 emulator.
- iOS forbids generating code at run time and loading a virtual machine dynamically.

## Decision

bodyjar has its own interpreter for Java bytecode and its own implementation of the classes that discs use. Both are
part of this repository and written in Rust, with parts of the class library in Java. There is no compiler to machine
code.

This was months of work instead of days, and correctness is on us. In return there is one implementation for all
platforms, and the set of classes to cover is fixed by the disc format.

## Alternatives

| Option | Why not |
|---|---|
| Ship an OpenJDK per platform | GPL, large, impossible on iOS, fragile on Android |
| Translate bytecode to Android's format | Android only, and still needs all the drawing classes |
| A Java VM on desktop, something else on phones | Two runtimes with two sets of faults |
| Draw menus on a server | Does not work for players on their own |
