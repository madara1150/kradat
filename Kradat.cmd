@echo off
rem Opens Kradat in its own Edge window. Needs Node.js and Microsoft Edge; nothing is sent out of this computer.
where node >nul 2>nul || (echo Node.js was not found. Install it from https://nodejs.org & pause & exit /b 1)
node "%~dp0server.mjs" --open || pause
