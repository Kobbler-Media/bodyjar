"""Compiling, packing and signing xlets, and the navigation every BD-J disc shares."""

import re
import shutil
import zipfile
from pathlib import Path

from . import navigation, tools

STAMP = (2026, 1, 1, 0, 0, 0)


def compile_java(sources, target, classpath=(), release=None):
    """Compiles for a disc: class version 50 when the JDK can still write it, else 52."""
    home = tools.compiler_jdk()
    if release is None:
        version = int(re.search(r'JAVA_VERSION="(\d+)', (home / "release").read_text())[1])
        release = 6 if version == 11 else 8
    shutil.rmtree(target, ignore_errors=True)
    target.mkdir(parents=True)
    path = ":".join(str(p) for p in [*classpath, tools.platform_jar()])
    tools.run(home / "bin/javac", "-nowarn", "-Xlint:none", "--release", release, "-encoding", "ISO-8859-1",
              "-proc:none", "-cp", path, "-d", target, *sources)
    return target


def java_files(*folders):
    return sorted(p for folder in folders for p in Path(folder).rglob("*.java"))


def pack(jar, *trees):
    """A JAR with fixed timestamps. Each tree is a folder or a (folder, prefix) pair; .java files are left out."""
    with zipfile.ZipFile(jar, "w", zipfile.ZIP_DEFLATED) as out:
        manifest = zipfile.ZipInfo("META-INF/MANIFEST.MF", STAMP)
        out.writestr(manifest, "Manifest-Version: 1.0\r\n\r\n")
        for tree in trees:
            folder, prefix = tree if isinstance(tree, tuple) else (tree, "")
            for path in sorted(p for p in Path(folder).rglob("*") if p.is_file() and p.suffix != ".java"):
                info = zipfile.ZipInfo(prefix + path.relative_to(folder).as_posix(), STAMP)
                info.compress_type = zipfile.ZIP_DEFLATED
                out.writestr(info, path.read_bytes())


PERMISSIONS = """<?xml version="1.0" encoding="UTF-8"?>
<n:permissionrequestfile xmlns:n="urn:BDA:bdmv;PRF" orgid="0x{organisation:08x}" appid="0x{application:04x}">
    <file value="true"></file>
    <applifecyclecontrol value="true"></applifecyclecontrol>
    <servicesel value="true"></servicesel>
</n:permissionrequestfile>
"""


def sign(disc, *jars, organisation=0x7FFF0001):
    """Signs with throwaway keys, so signed JARs differ from build to build."""
    work = tools.OUTPUT / "work/signing" / disc.name
    shutil.rmtree(work, ignore_errors=True)
    work.mkdir(parents=True)
    store, secret = work / "keys.p12", "testdiscs"
    binary = tools.compiler_jdk() / "bin"

    def keytool(*arguments):
        tools.run(binary / "keytool", *arguments, "-keystore", store, "-storetype", "PKCS12", "-storepass", secret)

    owner = f"CN={{}}, O=bodyjar test discs.{organisation:08x}, C=US"
    key = ("-keyalg", "RSA", "-keysize", "2048", "-sigalg", "SHA1withRSA", "-validity", "36500")
    keytool("-genkeypair", "-alias", "root", "-dname", owner.format("Test Root"), *key, "-ext", "bc:c=ca:true")
    keytool("-genkeypair", "-alias", "app", "-dname", owner.format("Test App"), *key)
    keytool("-certreq", "-alias", "app", "-file", work / "app.csr")
    keytool("-gencert", "-alias", "root", "-infile", work / "app.csr", "-outfile", work / "app.crt", *key[4:])
    keytool("-importcert", "-alias", "app", "-noprompt", "-file", work / "app.crt")
    for jar in jars:
        tools.run(binary / "jarsigner", "-keystore", store, "-storepass", secret, "-sigfile", "SIG-BD00",
                  "-digestalg", "SHA1", "-sigalg", "SHA1withRSA", disc.bdmv / f"JAR/{jar}.jar", "app")
    keytool("-exportcert", "-alias", "root", "-file", disc.root / "CERTIFICATE/app.discroot.crt")


def navigate(disc, *titles, top_menu="00000"):
    """First playback jumps to title 1, as commercial discs do."""
    index = navigation.Index(navigation.Hdmv(0), navigation.Bdj(top_menu, interactive=True),
                             [navigation.Bdj(t) for t in titles], 6, 1)
    disc.navigation(index, [navigation.MovieObject([navigation.jump_title(1)])])


def font_index(disc, *fonts):
    """Puts (name, style, file) fonts into AUXDATA with the DVB index that names them."""
    entries = ""
    for number, (name, style, path) in enumerate(fonts):
        shutil.copyfile(path, disc.bdmv / f"AUXDATA/{number:05}.otf")
        entries += (f"<font><name>{name}</name><fontformat>OTF</fontformat>"
                    f"<filename>{number:05}.otf</filename><style>{style}</style></font>\n")
    (disc.bdmv / "AUXDATA/dvb.fontindex").write_text(
        '<?xml version="1.0"?>\n<!DOCTYPE fontdirectory PUBLIC "-//DVB//DTD Font Directory 1.0//EN"\n'
        f'"http://www.dvb.org/mhp/dtd/fontdirectory-1-0.dtd">\n<fontdirectory>\n{entries}</fontdirectory>\n'
    )
